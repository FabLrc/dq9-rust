# Characters: a map's cast, `.chr` archives and `.bcfg` tables

Implementation: `crates/dq9-formats/src/cast.rs` (`load`, `run_placements`, `Story`,
`Placement`, `Npc::appearance`, `initial_motion`, `sprite_stand`) and
`crates/dq9-formats/src/chr.rs` (`Chr`, `MotionTable`, `role`, `Motion::advance`); the hero
(parts, assembly, gaits): § "The hero". Reading from
RAM: `melonds::State::npcs` and `State::story`. Tools:

```powershell
cargo dq9re cast M01                                   # prologue (1.1.1, day)
cargo dq9re cast M01 --chapter 2 --night --quest 4=3   # another point in the story
cargo dq9re cast C01M09 --state build/melonds/demo.ml1 # compared with the NPC table in RAM
cargo dq9re chr data/chara_sub/s017.chr                # member roles, motions
```

Sources: ARM9 code and `ov_017` (European addresses below), USA decompilation
(`src/Resource/BCFG.cpp`, `src/World/Object3D.cpp`, Unlicense), DQIX wiki (pages Area-Cast,
Motion-Tables, Sprites, Character-Parts: hypotheses rechecked in the code). The
`place.bin` records are called "tags" there; here "type n records"
(`table.md`).

## Loading chain

After the map is assembled (`map-archive.md`), `ov_017::021a2c14` (`Cast_LoadMap`):

1. opens `data/scenario/%s.npc` (NARC), `%s` = first three characters of the map code,
   or `F` alone for `F*` maps (`cast::archive_path`);
2. runs each member whose name contains `place.bin` with `Place_Run` (`0x0206da90`):
   (chapter, stage, sub-stage) of the current track (`Save_Chapter`…), map
   id; each run **starts from an empty list** (only the last one counts; there is only
   one per archive);
3. runs each `npc.bin` member with `Cast_RunNpcBin` (`0x02064e3c`); on maps whose
   name contains `R0` except `R05`, `0x02064e98` adds visitors drawn from the save's zone
   block (**not modelled**);
4. builds the NPC table (`NpcTable_Build`, `0x0203d038`), then applies the snapshot
   kept for this map (`0x0203e2d4`, § "The NPC snapshot");
5. puts on the ground each NPC with neither flag `0x800` nor `0x1000`: `Zone3D_GroundHeight`
   (`0x02018fcc`) casts a ray from `y + 1` to `y − 10` in a ±0.5 square and returns the height
   hit + 0.1 (`0x199`). With no map collision here, `cast` returns the file height.

The NPC table (`g_NpcTable`, `0x021075f4`, returned by `0x0203cf5c`): `+0xc` 32 entry
pointers, `+0x8c` count, `+0x90` cast list, `+0x94` placement list.

## The NPC snapshot (`0x0203e0b0`, `0x0203e2d4`)

**Found** by decompiling (Ghidra, EU addresses) the `Cast_LoadMap` call at `0x0203e2d4`
(`ov_017::021a2c14+672`, argument: the current map number) and its writer
`0x0203e0b0`, called by `ov_001::02154f24` (`+184`, `+276`), `ov_017::021a1284`,
`ov_017::021c0850`, `ov_017::021b1564` and `ov_011::02184cc0` (`xrefs`).

NPC table fields: `+0x1de` snapshot map (0: none), `+0x1e0` entry
count, `+0x1e4` mask by entry rank, `+0x9e` 10-byte entries (5 `s16`):

| Word | Written by `0x0203e0b0` | Read back by `0x0203e2d4` |
|---|---|---|
| 0–2 | position `fx32 >> 4` (sprite `+4`, else object `+0x44`) | `<< 4`, copied back to the same place |
| 3 | angle (`0x0203cdd0` of the sprite, else object `+0x54`) | `0x02040b2c`, `0x02040af0`, and `0x02033874` for an object at `+0x1c` |
| 4, bits 0–8 | member number (`0x02040528`) | key: the entry applies to the NPC of the new cast that has this number |
| 4, bit 9 | object flag `0x8000` (cleared by action 0x7c) | set: restores `0x8000` |
| 4, bits 10–14 | count `n` of unfinished nodes (`+0xc == 0`) at the head of the movement queue (`0x02040538`, `+0x34`) | the first `n` nodes become unfinished again, the following ones finished |
| 4, bit 15 | movement state `(+10 & 0x3f) >> 3 == 3` | restores this state |

Bit `n` of `+0x1e4` copies flag `0x40000` of the entry of rank `n`; the read-back
sets it on the entry of the **same rank** in the new table. When `+0x1de` differs from the map,
nothing is restored. In both cases `0x0203e2d4` ends with `+0x1de = 0`, `+0x1e4 = 0`:
**every cast load consumes the snapshot**, then, if `GameState +0x7e7e` ≠ −1,
it moves the object of `0x0203df78` to `+0x7e78..+0x7e7c` and resets `+0x7e7e` to −1. The
restored positions then go through ground placement again (step 5).

**Event start** (`ov_001::02154f24`). Field `+0x50` of the event task: value
21 of the type 102 record of the event list (`EventRecord_Build`,
`0x02071218`, 16 bits; bit 3 cleared when `0x0202c540` returns non-zero). If `+0x50 & 1` and
`TestFlags00(0x1000)` is zero: snapshot (`0x0203e0b0`), cast teardown
(`ov_017::021a316c`) and `+0x90` = size of its memory, handed to the event. Otherwise, if
`+0x50 & 4`: snapshot and teardown only. **End** (`EventTask_Update`,
`ov_017::021bc77c`): if `TestFlags00(0x1000)` is zero or no event is chained
(`+0x11a`), `+0x90 ≠ 0` (memory recreated, then `+0x90 = 0`) or `+0x50 & 4` rebuilds the
cast (`ov_017::021a2fa0`) **before** `Trig_Fire(0xb)`. Consequence: the cast
comes back as the event found it (positions, angles, 0x7c removals kept), at the
story point of the event's end; a later rebuild (action 0x8d, task
0x30) finds the snapshot consumed and restarts from `place.bin`.

ROM check (`event_records_say_which_scenes_keep_the_cast_aside`): value 21
is 0x4 for 21500, 21507, 21520–21522, 0x1 for 21510, 21593, 21595, 0x40 or 0x140 for the
prologue cutscenes 1130–1620; 29 records of `eventlist6.bin`, 1 of `evl_quest.bin`
and 118 of `eventlist_lv5.bin` have bit 0 or 2.

**Modelled** (`EventPlayer::keep_cast`, `cast_rebuilt`, `cast_loaded`, `App::reload_cast`):
the snapshot taken at the start of an event with bit 0 or 2 set (after loading
its map), the rebuild at event end before event 11, the restoration of
positions (to 1/256), angles (to 1/4096) and removals on the same map, its
consumption by every cast load (event end, 0x8d, map
load). Test: `the_end_of_21595_rebuilds_the_cast_with_the_poses_and_removals_kept_at_its_start`.
The table the teardown empties is what the scene is drawn with: the instances of the map's
NPCs are hidden while the scene plays, and the rebuild at its end replaces them (§ "The map's
cast during a scene", test `a_scene_that_sets_the_cast_aside_draws_no_map_npc`).

**Not modelled**: the rest of the teardown (`ov_017::021a316c` also destroys the field
monsters `0x70..0x9f` and the characters `0xc9`–`0xce`; the map's NPC objects are not freed
here, their instances are hidden); bits 10–15 of word 4 and the `0x40000` mask; the `+0x7e7e`
jump; the other
writers (`ov_017::021a1284`, `ov_017::021c0850`, `ov_017::021b1564`,
`ov_011::02184cc0`, role **[unknown]**). **[hypothesis]** `TestFlags00(0x1000)` is zero: this
flag is not modelled, so bit 0 always suffices and the rebuild happens
even before a chained event (native 538). **[hypothesis]** a chained event
reads back its own record (`+0x50`): the application decides on the rebuild based on
the event that ends. The flag may be set in `9310`, whose record has bit 0 and whose script
binds NPC 40 (a mode 4 member finds nothing in an emptied table); the application then keeps a
bound NPC drawn whatever the record says.

## `<zone>npc.bin`: the cast

Record table; handlers `{1, 2: nothing; 3: Cast_RecMember}`
(`g_CastHandlers`, `0x020f05f8`). Type 3 (`0x02064d58`), `0x14`-byte node:

| Field | Node | Meaning |
|---|---|---|
| 0 | `+0` u16 | NPC id (dialogue files `NNN_<lg>.bin`, placements) |
| 1 | `+2` | kind: 0 sprite, 1 nothing (thing to examine, `dialogue.md`), 2 model, 5 monster; 4 = visitor (set by `0x02064e98`, absent from the data) |
| 2 | — | Japanese name, read then discarded |
| 3 | `+4` (12 bytes, `strcpy`) | resource name (`n003a`, `s017`, `z015d`) |
| 4 | `+3` | **[unknown]** (0, 1 or 2) |

A record is kept only if the NPC has a placement chain (see below), and not
for NPCs 1 to 63 of maps 50101 to 50523 (`0x020981f4`, `0x02098278`: visitors). The
nodes are **prepended**: the NPC table is in reverse file order.

## `<zone>place.bin`: the placement script

Record table where each type is an opcode (`g_PlaceHandlers`, `0x020f0994`,
types 3 to 22). Context `g_PlaceContext` (`0x02108cec`): `+0` sub-stage, `+1` stage,
`+2` chapter, `+4`/`+8` last quests of types 21/14, `+6` last NPC of types 14/21,
`+0xa` **counter** (incremented by types 3, 4, 5, 14, 21, and 17 if it has at least 9
fields), `+0xc` map, `+0x10` list. `Place_Run` resets `+4`, `+6`, `+8` to −1 and the counter to
0 before each run except the very first of the game (zero BSS values: identical
effects, checked case by case).

**Persistent fields.** The table reader (`Tbl_Next`, `0x020307e0`) decodes a
record's fields into an array it never clears: a short record that reads past
its fields reads **those of previous records**. Examples: a five-field conversation
zone takes the label from the previous field 5; a two-field type 8 segment, the
previous length. Reproduced by `table::Fields`; no record of the 508 maps reads
a never-written field (test `casts_resolve_to_existing_archives`).

### Records that place

Conversions: float × 4096 truncated (`fx32`, `Script::Parameter::ToVec3fix`); the angle in
radians × 4096 is kept on 16 bits (`+0x1c`). "Time": 0 day only, 1 night
only, any other value always (`Save_IsDaytime`, `0x020103c4`: save `+0x3dc` ≠ 0).
A progress value is `chapter × 1000 + stage × 10 + sub-stage`.

| Type | Function | Fields | Effect |
|---|---|---|---|
| 3 block | `0x0206c020` | map, NPC, x, y, z, angle, (motion) | if the map is this one: fewer than 3 fields → removes the NPC, else places; another map does **nothing** |
| 4 point | `0x0206c108` | chapter, stage, sub-stage, time, map, NPC, x… | counts if all three equal the progress and the time fits; other map → **removes** the NPC; fewer than 7 fields → removes; else places |
| 5 interval | `0x0206c2d0` | from (3), to (3), time, map, NPC, x… | counts if `from ≤ now ≤ to` and the time fits; other map → removes; fewer than 10 fields → removes; else places |
| 14 quest | `0x0206cbdc` | quest, condition, time, map, NPC, x… | see "Quests"; fewer than 6 fields → removes |
| 17 flags | `0x0206d4f0` | (flag, set)…, time, map, NPC, x…, (motion if even count) | fewer than 9 fields: ignored; each pair: high part 1 → `Flags_Test(n)`, 2 → `Flags_TestExt(n)` (n ≥ `0x400` offset by `0x6fa`), other → ignored; the time is not kept |
| 21 quest and interval | `0x0206cf68` | quest, condition, from (3), to (3), time, map, NPC, x… | quest as 14, then interval and time; fewer than 12 fields → removes |

The optional field after the angle (`+0x1e`) is the model's **initial motion index**
(see below). Removing (`Place_Remove`, `0x0206dd78`) detaches the NPC's whole chain: a
following record can place it again.

### Chains and priorities (`Place_Insert`, `0x0206db58`)

Each NPC has a chain of `0x78`-byte nodes (`Place_InitNode`, `0x0206bf3c`); its head
is where it stands. Node class, lowest at the head:

| Class | Node |
|---|---|
| 0 | type 17 (`+0xa` bit 2) |
| 1 | type 21 (`+0xa` bit 6) |
| 2 | type 14 (`+0x46` ≥ 0) |
| 3 | non-zero start stage and zero end stage: type 4, or "open" interval |
| 4 | other interval |
| 5 | block |

At equal class, classes 1 and 4 put the **earliest start** first (bytes `+4..+6`),
then the oldest record; the others, the oldest record. A node that
gets ahead of no other is **dropped** (it would never be at the head). The node keeps the
counter value (`+0x44`): this is how the following records find it.

### Quests (types 14 and 21)

Condition (field 1) on the quest's nibble (quest manager `+0x2cc`, `0xcc`
quests, `Quest_State` = 2 low bits): 0 in progress (state 2), 1 bit 2, 2 completed (3), 3 offered
(1), 4 bit 3 and state 0, −1 state 0; any other value: always true.

For the same NPC (counter `+6` changes with the NPC and resets `+4`/`+8` to −1), a completed
quest is **ignored** if a completed quest with a higher number has already been handled by a
record of the same type; and any type 14 is ignored after a successful type 21 with quest > 0.
Example: C01M09, NPC 10, quest 4 completed → the type 14 node gets ahead of the block.

### Records that complete the last placement

They look, in the chain of the NPC of field 0, for the node made at the current counter; without it,
nothing.

| Type | Function | Fields | Node |
|---|---|---|---|
| 6 | `0x0206c4f8` | NPC, f1–f4, label | conversation zone added at `+0x40`: max x and z, min x and z (× 4096); `Talk_NearestNpc` (`dialogue.md`) |
| 7 | `0x0206c624` | NPC, max x, max z, min x, min z | zone `+0x24..+0x30`, mode `+0x1f` = 7 **[hypothesis: wander zone]** |
| 8 | `0x0206c704` | NPC, direction, distance | mode 8, `+0x22` = direction, zone = position ± distance·(sin, cos) reordered max/min **[hypothesis: back and forth]** |
| 9, 10 | `0x0206c83c`, `0x0206c948` | NPC, (x, y, z)… | looped path `+0x34`, mode 9 / 10; 9 also writes the point count − 1 in the low byte of `+0x22` |
| 11 | `0x0206ca4c` | NPC, values… | OR into flags `+0xc` (64 and 4096 in the data) |
| 12 | `0x0206cae8` | NPC, NPC | `+0xb` **[unknown: linked NPC]** |
| 13 | `0x0206cb58` | NPC, f | `+0x38` = f × 4096 (`0x7a` by default), given to the object by `0x02040c0c` **[hypothesis: speed]** |
| 15 | `0x0206d3e4` | NPC, angle | `+0x3c`, flag `0x800`: **seated** NPC (see sprites) |
| 16 | `0x0206d474` | NPC, x, y, z | `+0x48`, flag `0x2000`: shared `data/chara_sub/s069.chr` object, at NPC scale **[unknown]** |
| 18 | `0x0206d744` | NPC, n, (f) | `+0xa` bits 3–5 = n, `+0x60` = f × 4096 **[unknown]** |
| 19 | `0x0206d7f4` | NPC, archive, motion | `+0x54` path under `data/`, `+0x58` motion name (see "Initial motion"); a null archive makes the game copy from address 0, a load that then fails (equivalent to "none") |
| 20 | `0x0206d8f8` | NPC, f1, f2, f3 | `+0x5c` = (f2, 0, f3, f1) × 4096 **[unknown]** |
| 22 | `0x0206d9e8` | NPC, r, g, b | `+0x20` = r \| g≪5 \| b≪10, `+0xa` bit 7: colour **added** (saturated) to the model palette (`0x0203db54`) |

## What gets drawn (`NpcTable_Build`, `0x0203d038`)

One `0x20`-byte entry per cast NPC, in list order: `+0` flags
(the placement's are added, `0x02040550`), `+8` cast node, `+0xc` placement
node, `+0x10` `s069` object, `+0x14` sprite, `+0x18` model, `+0x1c` game object.

| Kind | Body |
|---|---|
| 2 | model `data/chara_sub/<name>.chr`, `Object3D::LoadFromCCHROrCMOTArchive` (`0x02036814`) |
| 5 | monster: member `<name>.mon` of `data/pack_lv5/enemy.gp2` (NARC), its first `.cchr` member (LZ10) loaded as a model |
| 4 | visitor (character from another player's party) |
| other | sprite object; sheet loaded only if the kind is 0 and the name non-empty: `<name>_s.spr` if the placement has flag `0x800` and `data/ani/<name>_s.spr` exists, else `<name>.spr`; the loader prepends `data/ani/` (`0x0203fcf0`) |

Then, with the placement: position (`0x02040784`: sprite `+4`, `Object3D +0x44`), rotation
`(0, angle, 0)` (`0x0204086c`: sprite `+0x14`, `Object3D +0x50..+0x58`), model scale
`0x10a` (≈ 0.065), initial motion, tint (type 22), seated sprite (`+0x90` = type 15
angle).

**Units.** Positions and angles are in world-object units (`fx32`, radians ×
4096), the same as the hero's position (`Object3D +0x44`): in `demo.ml1`, the hero and the church NPCs
are in the same frame. Each interior is a separate map, with its own
origin.

### Initial motion of models

1. `NpcModel_SetMotionIndex` (`0x020415a8`) → `Object3D::MaybeSetBCFGAnimation`
   (`0x020370b0`) with placement byte `+0x1e` (0 by default) on the table of the NPC's
   archive (first package); time starts at the start of the entry.
2. If type 19 names a motion: `Object3D::MaybeSetRegularAnimation` (`0x02036e44`)
   looks for this name in the packages in order (its own, then the type 19 one, appended at
   the end) and only keeps a motion that has animation files; time starts at 0.

`cast::initial_motion` returns `(package, index)`. Example: `s017` in M01 at the prologue:
`stand`.

### Sprites: displayed direction

`NpcSprite_FaceCamera` (`0x0203cbe8`) picks the animation each frame from the NPC's angle
minus the camera's (`0x0202e800`), brought into [0, 2π[: eight sectors centred on
multiples of π/4 (`FX_Div((a + 2π)·8 + π, 2π) >> 12 & 7`), table `0x020e7948` to the names at
`0x020efd00`: `stand_down`, `stand_r_down`, `stand_right`, `stand_r_up`, `stand_up`,
`stand_l_up`, `stand_left`, `stand_l_down` (`cast::sprite_stand`). Seated NPCs
(sprite flag 8) add the type 15 angle and read another table (indices 16–20:
`sleep_*`); other modes use four sectors (`0x020e7928`, `0x020e7930`)
**[not modelled]**. The `.spr` format is described by the wiki (Sprites) **[not implemented here]**.

## `.chr` archives

Uncompressed NARCs (2,683 in the ROM). Role of a member from its name (`strstr`,
`chr::role`):

| Member | Role |
|---|---|
| contains `.nsbmd` | model (only the first counts) |
| contains `.bcfg` | motion table (only the first counts) |
| `<motion>.nsbca/.nsbma/.nsbtp/.nsbta` | the motion's animations |
| `.beff`, `.bact` | effect and action scripts (read elsewhere) |

Two loaders:

- **per motion** (`LoadFromCCHROrCMOTArchive`, `0x02036814`, NPCs and monsters): for each
  motion in the table, members named exactly `<name>.<ext>` in the order nsbca, nsbma,
  nsbtp, nsbta (`object3DsData.extensionLookup`); a motion without files plays nothing
  (`Chr::motions`);
- **four-slot** (`InternalLoadFromCHRArchive`, `0x0203644c`, effects and objects):
  every member whose name contains an animation extension fills the slot of its
  kind, the last one wins (`Chr::slots`).

### Playing a motion (per-motion package)

`Object3D::AdvanceAnimations_v1` (`0x02035188`): time (`fx32`, in file frames)
advances by `speed × delta × object speed` (rounded products) and loops over
`[0, frame count − 1[`; `delta` = 4096 per 17 ms of game time
(`GameState::CalculateDeltaTime`, `0x02010160`). The table's `start`/`end` bounds
only serve four-slot packages (`AdvanceAnimations_v0`): in NPC `.chr` files
they designate slices of an old single animation (`walk` 10–18, `step_left` 10–14…)
**[hypothesis]**. `Motion::advance`.

## `.bcfg` tables (`BCFG::LoadFromScript`, `0x0203462c`)

Record table run with `bcfgScriptOpcodes` (decompilation, `BCFG.cpp`):

| Type | Fields | Effect |
|---|---|---|
| `0x64` | n | reserves n motions (the table restarts from zero) |
| `0x66` | name, start, end, speed | adds a motion if there is room left (values × 4096; name copied on 16 bytes) |
| `0x6a` / `0x6c` | n / motion, time, value | reserves n marks; adds a mark **at the head** of the motion's list **[unknown]** |
| `0x6d` / `0x6f` | n / motion, time, sound | same for cues played when the normalised time crosses the value (0: at start and on each loop, 1: at the end) |
| `0x71` | bone | root bone (`waist` if absent) |
| `0x65`, `0x6b`, `0x6e` | — | nothing |
| others (`0x67`–`0x69`, `0x70`) | — | no handler: ignored |

Capacity overflows and unknown motions are ignored as in the game.

## The hero (`dq9_formats::hero`, `dq9_render::hero`)

Implementation: `crates/dq9-formats/src/hero.rs` (`HeroLook`, `ItemModels`, `Outfit`),
`crates/dq9-render/src/hero.rs` (assembly, `Gait`), `AnimatedScene::add_hero`. Tool:

```powershell
cargo dq9re hero                                   # new-game hero: resolved parts
cargo dq9re hero --save rom/dq9.sav                # hero from a save (--character N for another one)
cargo run -p dq9-app --release -- --map M01 --frame 30 --walk "-x:5" --start=-1.74,1.22 `
    --eye=-1.5,0,-3 --target=-3,-0.6,1.2 --screenshot build/scratch/app/hero.png
```

Sources: DQIX wiki (Character-Parts, Character-Presets, Single-Questions, Motion-Tables,
Weapon-Positions: everything there is read from the European ROM, rechecked below), ARM9 code for
the animation tables, melonDS RAM for the scale.

### A human character is a set of parts

A character's ten equipment slots h0–h9 (`CharaParts_GetPartNumbers`, USA
`func_02072afc`; h2 the face, h3 the hair) are **items**. Each item names a
model of `data/pack_lv5/chara_pc.gp2` by its id (`item_part`): the thousands
give the letter (12 `m` headgear, 13 `b` armour, 14 `a` arms, 15 `g` gloves, 16 `p` legs,
17 `r` shoes, 20 `w` weapon, 21 `s` shield), the rest the three-digit number: 13007 →
`p_b007`. The 14 preset ids without a part (wiki) also exist in
saves (13309 → `p_b309`, absent): the game ties them to another item's part
**[unknown]**; we fall back to the `p_p090` underwear.

- **Save** (`save.md`, `Character::equipment`, `face_item`, `hair_item`): face `+356` and
  hair `+358` are item ids 9020–9033 and 9000–9013 (real save:
  9027 and 9008); equipment `+352..+370`; byte `+372` bit 0 the gender (0 male, 1 female,
  from gender-restricted items, wiki), bits 1–3 skin tone, 4–7 eyes; `+373`
  hair colour; `+376`/`+378` body build.
- **Face and hair**: `itemdt_def.nat` (member of `data/prm/itemdt_def.gp2`, 32 bytes per
  record, id at `+4`); the word **8 bytes before the id** gives the
  model (`func_020de234`, wiki): bits 0–9 male number, 10–19 female number (999: the one of
  the other gender), bits 20–27 the letter (`h`, `f`). Checked on the 28 items for both genders:
  every part exists (`hero_parts_resolve`). Face 9024 = `p_f004` (male), `p_f014`
  (female); hair 9006 = `p_h060` (male), `p_h180` (female).
- **Hair shape** (`func_02072e94`, wiki): `a` without headgear, else the headgear
  number ÷ 100 indexes `"bbdcc\0cea\0"`; hundreds 5, 9 and ten or more **draw
  no hair**; a male with hair 9001 under a 3xx takes `f`. Model `p_h<nnn><shape>`,
  colour texture `p_h<nn><colour>a.nsbtx` (texture `p_h<nn>0a_00` bound by name; the
  colour is the save's hair colour **[hypothesis]**, wiki: "INFERRED"),
  colour 0 by default.
- **Arms, gloves, shoes** are **textures**: the `p_b…` body binds a material to
  `p_a000_00`, the `p_p…` legs another one to `p_r000_00`; the loaded file decides
  (`p_g<nnn>.nsbtx` if gloves are worn; shoes `p_r<nnn>.nsbtx`). With no gloves the name builder
  `func_02072e94` (EU `0x02072ea4`, `param_3 == 5`) tests the gloves halfword: when it is 8010
  or negative the number is the model number **of `records[0]`, the armour's record**
  (`func_020de234(records[0], sex)`, `param_5 = character + 0x194`, `ov_017` caller), the letter
  that of the arm record: `p_a<armour model for the sex>`. Not the arm item's model: a woman
  in armour 13390 (`itemdt_b` model 390 for both sexes) takes `p_a390` where her arm item 14390
  is model 391. Assembly places these files **before** the model's textures in the by-name
  lookup (`TextureSources`).

### Skin, eyes and brows (Character-Colours)

`data/chara/palette.bin` (672 bytes, byte-identical on the USA and European releases) is a
tagged table (`table.md`) run **once at startup** by `func_02099cb8` (EU `0x02099cc8`, USA
`0x02099cb8`) called from `main`'s `0x02000eac` (wiki). It clears `0x12c` bytes — the six
tables, back to back from `0x02109928` — loads the file and runs it with the handler table
`0x020f1574` (wiki). Each handler reads its record's values with `Tbl_FieldInt` and stores
each as a **halfword**, row after row (EU addresses; the wiki quotes the USA ones):

| Tag | Handler (EU) | Table | Rows × halfwords | What it is |
|---|---|---|---|---|
| `0x64` | `0x02099ad4` | `0x02109928` | 10 × 2 | brow pair of each hair colour |
| `0x65` | `0x02099b30` | `0x02109950` | 8 × 2 | skin ramp, two shades per tone |
| `0x66` | `0x02099b8c` | `0x02109970` | 8 × 4 | skin ramp, four shades |
| `0x67` | `0x02099be8` | `0x021099b0` | 8 × 8 | skin ramp, eight shades |
| `0x68` | `0x02099c44` | `0x02109a30` | 8 × 2 | eye pair of each eye colour |
| `0x69` | `0x02099ca0` | `0x02109a50` | 1 | **[unknown]** reader |

The file is a `Table`: one record per tag, `0x14`/`0x10`/`0x20`/`0x40`/`0x10`/1 integer
fields; `CharacterColours::parse` (`dq9_formats::hero`) checks the six tags, their row counts
and the single word (on the ROM: brows 0 `0x14e9 0x359d`, tone 3 shade 0 `0x46fe`, eyes 0
`0x2108 0x1084`, tag `0x69` `0x1086`).

**Where they go** — `func_020730e0` (EU `0x020730f0`, USA `0x020730e0`) is called for each
part index of `CharaParts_GetPartNumbers` (ten model numbers, index 4 repeating h3;
EU `func_02072b0c`); the appearance record is `save +0x14`: byte `+0x14` bits 1–3 the tone,
bits 4–7 the eye colour, `+0x15` low nibble the hair colour (wiki, re-checked in the
decompilation). It writes the cartridge's own palette words, not the texels:

- **Part 2 (face)**, `func_02099e18` (EU `0x02099e28`): copies into the face palette, at byte
  offsets `{4, 8, 16}` with lengths `{4, 4, 16}`: the brow pair at slots 2–3, the eye pair at
  4–5, the tone's **eight** shades at 8–15 (`0x67` table, tone × 16 bytes; tone > 8 returns).
- **Parts 0, 1, 5, 6**, `func_02099d34` (EU `0x02099d44`; `param_2` the part's `kind`, `param_3` the
  tone, `param_4` the byte offset): `kind` 1, 2 or 4 picks the two-, four- or eight-shade table
  (`+0x28`, `+0x48`, `+0x88` from `0x02109928`; any other `kind` copies nothing) and copies the
  tone's row to **byte offset 4 (slot 2) of the first palette** of the part's TEX0. The copy loop
  (`0x02099de4`..`0x02099dfc`) counts the palette block in 32-byte steps but **never advances its
  destination** (`r9` is set once, before the loop): the decompilation's "every palette" reading
  is wrong, only the block's first palette is written (when the block is longer than 32 bytes it
  starts `size & 0x1f` bytes in). Falsified on the disassembly, not on the decompiler's output.
- **Part 4** does the same at byte offset `0x10` (slot 8): the hair's **colour texture**
  `p_h<nn><colour>a.nsbtx` (the name builder `func_02072e94` with `param_3 == 4` appends the hair
  colour); its item is the hair item. Part 3 (the hair model) is never recoloured.
- **Part 7 (headgear)** is recoloured like parts 0, 1, 5 and 6 (jump table `0x020731c0`
  sends part 7 to the slot-2 write at `0x020731e0`). Who asks for which part: the field loader
  `ov_017` calls `func_020730e0` at `0x021b4020` for parts 0, 1, 2, 4, 5 (test at `0x021b3ff8`..`0x021b4008`)
  and for 6 and 7 (`sub r0,r9,#6; cmp r0,#1`, `0x021b400c`); `ov_015`'s list at `0x02193d48` is
  `0, 1, 5, 6, 4, 7, −1`. The list at `0x020e8856` (`0, 2, 1, 4, 5, 6`) is only
  `func_02073240`'s own. An earlier reading of this note took that list for the whole caller set
  and left the headgear painted: **refuted** by the `ov_017` call site. Helmets 12902, 12909
  and 12915 are kind 4 and their `p_m902`/`p_m909`/`p_m915` models have a full 32-byte first
  palette.

**Where `kind` comes from** (the former **[unknown]**). `func_020730e0` reads the part's worn item id
(`func_02072afc` builds eleven halfwords from the equipment block `+0x488` of the character: part 0
armour `+352`, 1 legs `+354`, 2 face `+356`, 3 and 4 hair `+358`, 5 gloves `+360`, 6 footwear `+362`,
7 headgear `+364`), finds the item's runtime record among the eleven 32-byte records at
`character +0x194` with `func_02083554` (the record whose halfword `+0x18` equals the id; the
decompiler drops this second argument, the disassembly `0x02073164`..`0x02073170` loads it from the
part's halfword) and calls `func_020de2a4(record, 1, sex)`. The records are the item table's
(`itemdt_<category>`, `item.md`) copied by `func_0208358c`; their word 0 is turned into a pointer to
the item's **stats entry** (`item.md`, the 32-byte entry the record's `+0x00` indexes), and
`func_020de2a4` reads **word 0 of that entry**: a man bits 15–18 (`(w & 0x7ffff) >> 15`), a woman
bits 23–26 (`(w << 5) >> 28`); a record of category 8–10 returns 0. (`param_2 = 0` would read bits
11–14 / 19–22; no caller here.) `dq9_formats::hero::ItemColours` reads it from the `def`, `b`, `u`,
`l`, `a` and `h` members; `HeroLook::part_items` names the item of each part.

Checked on the European tables (`the_heros_items_pick_their_ramps`, `every_kind_is_none_or_a_known_ramp`):
over the 245 `def` records and the 579 equipment records of `b`/`u`/`l`/`a`/`h`, **every value is
0, 1, 2 or 4**, for both sexes — a wrong bit position would spread the nibble over 0–15. Armour
13007 (the celestial costume) and its arm item 14007 are kind 1 (two shades), armour 13309 and arm
item 14308 kind 2, the stockings 16215, shoes 17120, halo 12805, hairs 9000–9007 and every face
kind 0, the gloves 15024 kind 0; hairs 9008–9010 are kind 4 for a man and 0 for a woman.

**Empty slots** (`func_02072afc`, literals `0x02072ca0`..`0x02072ca8`): an armour below zero reads
record **1000**, legs **8001**, footwear **994**; the arms word is the gloves, else the halfword at
equipment `+0x16` (**save `+374`**, the arm-skin item: 14308 in the demo save next to armour 13309,
14xxx records of `itemdt_def`), and when that is negative too, **8010** (kind 2). The four
defaults are kind 2 (four shades) for both sexes. `HeroLook::arms_item` keeps `+374`. The
creation flow writes none, so a look without one takes 8010 as the code does, except for the
starting costume: the hero object of the oracle state `pro1.ml1` (the member object with
vocation byte `+0x950` = 6, equipment block at state-file offset `0xf3cf8`) holds armour 13007
and **14007** at `+0x16`, so `part_items` gives armour 13007 the arm item 14007.
**[unverified]**: what the DS holds at `+0x16` for any other armour put on in play, and whether
14007 is written by the equip code (14000 + number fits 13007 but not 13309 → 14308) or by the
new-game setup. The arm texture of a hero without gloves is the armour record's model (above),
resolved with the `itemdt_b` table (`Outfit::resolve_with`); without that table the armour's
item number stands in (`p_a<armour number>`), as before this batch.

**Modelled.** `CharacterColours` (typed rows), `ItemColours`/`PartItems` (the kind source),
`ColourRule::{Face, Skin, HairSkin}` as pure writes (`recolour_rgba`/`recolour_entries` on one
palette, `recolour_block` on a TEX0 palette block, first palette only). `HeroRig::build` applies,
before `Builder` decodes the textures (the texels keep their indices):

| Part | Item | TEX0 written | Rule |
|---|---|---|---|
| 0 body model | armour (default 1000) | the model's own, first palette | `Skin(kind)`, slot 2 |
| 1 legs model | legwear (default 8001) | the model's own, first palette | `Skin(kind)`, slot 2 |
| 2 face | — | the face palette | `Face` (brows 2–3, eyes 4–5, tone 8–15) |
| 4 hair colour texture | hair item | the `p_h<nn><c>a.nsbtx` palette | `HairSkin(kind)`, slot 8 |
| 5 arms texture | gloves, else arm item (default 8010) | the arm/glove file | `Skin(kind)`, slot 2 |
| 6 footwear texture | footwear (default 994) | the shoe file | `Skin(kind)`, slot 2 |
| 7 headgear model | headgear (none: nothing written) | the model's own, first palette | `Skin(kind)`, slot 2 |

Without the item tables the arm texture keeps the four-shade ramp of `v3-hero-skin`. Tests:
`palette_bin_holds_the_six_colour_tables`, `the_cartridge_face_palette_matches_tone_three`,
`the_face_rule_writes_brows_eyes_and_eight_skin_shades`,
`a_body_part_takes_the_tone_ramp_in_its_first_palette_only`,
`a_block_longer_than_one_palette_starts_after_its_odd_bytes`,
`the_hair_texture_takes_the_ramp_at_slot_eight`, `an_items_kind_is_a_nibble_of_its_stats_word_by_sex`,
`empty_slots_take_the_default_records` (`dq9-formats`), `the_hero_decodes_its_face_and_arms_from_the_recoloured_palettes`,
`the_body_takes_its_armours_ramp_in_the_first_palette_only` and `the_headgear_takes_its_helmets_ramp`
(`dq9-render`: the built scene's textures equal a decode with only the first palette rewritten),
`bare_arms_take_the_armour_records_model` (`dq9-formats`, woman 13390) and `tests/hero_rom.rs`
(kinds on the cartridge, the helmets, the armour model of woman 13390 on the real tables, a
save's part items with `DQ9_SAVE`).

**The cartridge's painted palettes are not the generated rows.** The face palette of
`p_f004` holds brow pair 0, eye pair 0 and seven of tone 3's eight shades (the lightest is
`0x4afe` where the table has `0x46fe`); the body and arm palettes hold **painted** four-shade
ramps (`p_b007` slots 2–5 `3edc 2a39 0ce9 0066`, `p_a007` `3a9c 2619 0ce9 04a7`) that no tone
row reproduces. Because `func_020730e0` rewrites them, the new-game hero's face, hands and
arms change when the rule is applied (evidence `build/evidence/v3-hero-skin/`:
`default-before-close.png` 3751c7a29c78 vs `default-after-close.png` f8f6e071d935).

**Capture** (`--map M01 --frame 30 --walk -x:5 --start=-1.74,1.22 --eye=-1.5,0,-3
--target=-3,-0.6,1.2 --size 800x800`, before = the tree this batch started from):
`build/evidence/j5-hero-palettes/default-before.png` / `default-after.png` differ in 877 pixels
(bbox 654,305–680,384, max channel delta 113): the new-game hero's arm and sleeve, where the
arm item's kind-1 ramp now replaces two shades instead of four and the body's first palette takes its
kind-1 ramp; with the demo save (`save-before.png` / `save-after.png`, 3,992 pixels, max delta 76)
the gloves (kind 0) keep their painted palette where the former four-shade ramp recoloured them.
Face and hair pages are unchanged by this batch (hair 9006/9008 of a woman: kind 0).
No melonDS capture of the same save was taken; the remaining difference to the DS is
unmeasured **[unknown]**.

**Not modelled / [unknown].**
- A kind-4 ramp (16 bytes) written at byte 4 of the one 16-byte arm file (`p_a…nsbtx`, eight
  colours): the DS writes past the palette; we skip the write.
- The body's second and third palettes stay as painted: the DS never touches them (above).
- The hair model's own palettes, and what the second list at `0x020e8856+14`
  (`0, 1, 4, 5, 6, 7, 8…`) is for.
- Default records 1000/8001/994 name body, legs and shoe models (`p_b042`…, `p_p090`, `p_r090`
  by their model words); the repo still draws the `p_p090` underclothes for an empty armour slot.
- Hair colours: the skin ramp of `GetItemSkinShades` (`0x020731f0`, wiki) is not applied.
- What reads the `0x69` word.

### The rig and assembly

Body and legs carry the same 14-bone skeleton (`root`, part, `waist`, `chest`,
`arm0L/1L/0R/1R`, `head`, `usiro`, `leg0L/1L/0R/1R`); animation tracks are read by
**object index** (`JointAnimation::transforms`), so the same animation poses both. Face,
hair and headgear have only one bone of their own: they are posed at rest then moved by the
body's `head` bone matrix, the one its render commands hold after
`MulObject(head)` (`object_worlds` replays the matrix stack). Checked: face and
hair land on the neck (total height ≈ 21 model units, test
`hero_model_follows_its_gait`). The parts are merged into a single scene model.

**Scale.** Hero object in RAM (`demo.ml1`, `Object3D+0x5c`, fix16 ×3): `(0xec, 0x109,
0xec)` for body-build words `0xe39` and `0xffb` in the save: `0x10a × word / 4096`
truncated, on x and z for width, y for height (same `0x10a` as NPCs). Object
rotation: game angle (0 faces +z), `dq9_core::field::angle_of_yaw`.

### Motions

The game picks a character's animation by state (`Character_UpdateAnimation`,
`0x02033de4`): state `+0xbe`, kind `+0xc0`; the next kind is `g_CharaStateKinds[state × 13 +
kind]` (`0x020ef9c4`, read in RAM) and `Character_PlayKindAnimation` (`0x02033bb0`) plays the name
`g_CharaKindNames[kind]` (`0x020ef994`) or, for kind 0, `g_CharaIdleNames` (`0x020ef978`) depending on
the expression (`+0xc1 >> 4`). Result: **idle (state 0) → `stand`, keypad walking
(state 1) → `run`**; the game plays `walk` only from scripts (natives 210…). The names come from the
`mp%02d%02d` packages (body `02`, weapon motion set `00` with no weapon, wiki):

| Gait | Package (`chara_pc.gp2`) | Motion | Speed (`.bcfg`) |
|---|---|---|---|
| idle | `mp0200n` | `stand` | 0.1 |
| walk | `mp0200ne` | `walk` | 0.1 |
| run | `mp0200n` | `run` | 0.4 |

`stand` exists in three packages (`n`, `f`, `n2`): we take `n`, the one that moves the
character the least (wiki) **[hypothesis]**; "per motion" playback (`AdvanceAnimations_v1`,
loop over `[0, frames − 1[`). **Gait choice in the application** (`Gait::from_speed`):
idle (stand) when the horizontal displacement measured over the update is under 0.05 units/s,
run otherwise. The game plays `run` for state 1 whatever the speed; a former threshold
(`RUN_SPEED` = 5, walk below it) played `walk` on stairs, whose slope shortens the horizontal
displacement (`movement.md` § "Stairs and the run cycle"). `walk` stays available to scripts
(`HeroRig::play`).

### Default appearance (new game)

`HeroLook::new_game` / `HeroLook::for_sex` (the creation screen's starting point): male, face
9024, hair 9006 (male presets from `charapreset.bin`), skin tone 3, Celestrian outfit from the
start of Angel Falls **[hypothesis]**: celestial costume 13007, celestial stockings 16215,
celestial shoes 17120 and halo 12805. With `--save`: the hero of the current slot (first
character of the party). Tone 3 is the tone the cartridge's face palette is painted for
(§ "Skin, eyes and brows"), but that palette is one shade off the generated row and the
body/arm palettes are painted, so applying the rule changes those pixels relative to a capture
taken before it. The sex-dependent values come from the creation table below.

### Character creation (overlay 9)

The title's **Create a new adventure log** runs overlay `ov_009`, not the field: the overlay's
allocator is `ov_009::021842a0`, its reset/initialiser `ov_009::0218454c`, and the state machine
that builds the preview `ov_009::02185634`. The screens are pages of one editor (`+0xc58` is
the page, `+0xc59` its step), dispatched by `ov_009::02184a18` through the table at
`0x0218ab9c` (two words per page: the handler, then a flag). The editor starts on page 1
(`ov_009::02185634`'s last step calls `func_ov009_021855dc(param_1, 1)`) and chains
1 → 2 → 3 → 4 → 5 → 6 → 7 → 8 → 9 → 10 → 11; the pages, the option count each list offers
(`func_ov009_02188c2c` passes it to the widget) and the byte each edits:

| Page (`+0xc58`) | Function | Options | Field | Saved as |
|---|---|---|---|---|
| 0 | `ov_009::02185634` | — | the page's assets, the preview model's repaint | — |
| 1 | `ov_009::021863d0` | 2 | sex, `+0xda3` (0 man, 1 woman) | `Character+0x174` / 372, bit 0 |
| 2 | `ov_009::021865dc` | 5 | preview size, `+0xda4` | not stored (see below) |
| 3 | `ov_009::021868c4` | 10 | hair style, `+0xdac` | `+0x166` / 358 (item 9000 + preset) |
| 4 | `ov_009::021869d8` | 10 | hair colour, `+0xdae` | `+0x175` / 373 low nibble |
| 5 | `ov_009::021866f0` | 10 | face, `+0xda6` | `+0x164` / 356 (item 9020 + preset) |
| 6 | `ov_009::02186aec` | 8 | skin tone, `+0xdaa` | `+0x174` bits 1–3 |
| 7 | `ov_009::02186c00` | 8 | eye colour, `+0xda8` | `+0x174` bits 4–7 |
| 8 | `ov_009::02186e00` | — (8 glyphs) | name, `+0xdb0 + sex × 4` buffer | glyph indices, `Character+0x140` / 320 |
| 9 | `ov_009::0218742c` | — | between the name and the preview (below) | — |
| 10 | `ov_009::02187b34` | — | 3D preview: the hero's models, the view, the fades | nothing |
| 11 | `ov_009::021883cc` | — | fade out, then page 12 ends the editor | — |

**How a page works.** Every option page is the same three steps (`ov_009::02188c2c` builds the
list with its grid: 5 columns × 1 row on page 2, 1 × 2 on page 1, 5 × 2 and 4 × 2 on the
appearance pages, `ov_009::02188d9c` places it, `ov_009::02188e70` maps a selection to the
screen). The list widget (`0xbec`) holds the page's options; up/down move the selection and the
model is repainted on each change (`func_ov009_02188ee8` sets `0xd9c` bit `0x10`, writes the
page's byte in its `switch` — case 1 `+0xda3`, case 2 `+0xda4`, … — and calls
`func_ov009_02188944`), so the preview is live. The page's accepted button (A, key mask `1`)
returns `-2` and the page advances, B (mask `2`) returns `-3` and goes back (page 1's B leaves
the editor through page 11); the page tabs jump with `100 + page` when the page was already
reached (`+0xda0 + sex`).

**Page 2 is a size preset, not a face offset.** `ov_009::02188bf8` reads a pair of FX12 factors
from `0x0218aa70` — a pointer table at `0x02188c28` picks the sex's row (`+0xda3 × 0x14`) —
five pairs per sex, `+0xda4` the selection, both sexes seeded on 2. `ov_023::021e5e68` applies
the pair as the preview model's Object3D scale: x and z are `(width × height + 0x800) >> 12`,
y is `height`, and the object's attached sub-objects (`+0x408`, `+0xac`, `+0x35c`) get the
inverse, with `+0x560`/`+0x60c` and `+0x158`/`+0x204`/`+0x4b4` compensated, so the attachments
keep their proportions while the body widens or heightens. Page 10 reads the same pair back from
the model (`+0x4a0`, `+0x4a2`) to scale a second object. The pair never reaches the save: the
confirmed record keeps its own build (`+376`/`+378`).

| Preset (`+0xda4`) | Man (width, height) | Woman (width, height) |
|---|---|---|
| 0 | 3768, 4255 | 3768, 4177 |
| 1 | 3637, 4136 | 3641, 4091 |
| 2 (default) | 3850, 4014 | 3809, 3973 |
| 3 | 4132, 3891 | 4132, 3891 |
| 4 | 3870, 3764 | 3768, 3764 |

**Page 9** (`ov_009::0218742c`) sits between the name page (its accept calls
`021855dc(param_1, 9)`) and the preview: a five-row text window (`0205eaa0(..., 5, 0)`), a
selection of 0 going on to page 10 and 1 (or B) going back to page 8. With the `0xd95` mode
flag clear it copies the eye colour table's byte into the preview model (`+0x56a`); with the
flag set (`0xd95 == 1`) it picks a random `chara_pd` model for the created character's slot
(`02083ca0`, `NextRandomMax(&random, 0x10)`) and builds its colours from `iRam02187b24`'s
seven-entry table. What the flag selects — the hero's log or a party member — stays
**[unknown]**; the port does not model this page.

**Page 10, the preview.** The page is a small state machine (`+0xc59`): it fades the screens,
loads two models from `data/pack_lv5/chara_pd.gp2` (`str_cm` name ids `0x7d1 + sex × 100` and
`0x7d2 + sex × 100`, resolved through the page's string list at `+0xe0`) and one plain file
(`0x898`) into a `TextureArena`-backed `Object3D` (`+0xcd8`), gives each `Object3D`
(`+0xb8`-block and `+0x878`, and `+0xcd8`) its regular animation (id `0x9c4` for the hero, the
literal `"0"` at `0x0218ad41` for the second object — a string, as `MaybeSetRegularAnimation`
takes a name), scales `+0x878` from the page-2 pair, copies the models' positions, hides the
text window, and fades through timers `0x1e` (30), `0x96` (150) and `0x78` (120) ticks —
about 4.5 s at 60 Hz — before going to page 11. Before that it moves two 3D view objects
(`+0x16c` and `+0x1bc`) to the constant vectors at `0x0218aa28` `(0, 0xf800, 0x42ccc)` and
`0x0218aa34` `(0, 0xf800, 0)`, over `0x1e000` ticks: whether those are an eye and a target, and
in which units, is **[unknown]**.

**The option tables.** `ov_009::02188b14` copies a ten-entry shared table — ten bytes `00..09`
at `0x0218a9bc` (overlay file `0x671c`) — then overwrites a per-sex prefix: type 5 (face)
`[4, 0, 1, 2, 3]` for a man and `[1, 0]` for a woman, type 3 (hair) `[6, 0, 1, 2, 3, 4, 5]` for
a woman (a man keeps the shared table). The value names item `9020 + value` (face) or
`9000 + value` (hair), so the ten options are:

| Page | Man | Woman |
|---|---|---|
| face items | 9024, 9020, 9021, 9022, 9023, 9025, 9026, 9027, 9028, 9029 | 9021, 9020, 9022, 9023, 9024, 9025, 9026, 9027, 9028, 9029 |
| hair items | 9000 … 9009 | 9006, 9000, 9001, 9002, 9003, 9004, 9005, 9007, 9008, 9009 |

The hair colour, skin tone and eye colour lists index the `palette.bin` rows directly: ten
brows rows, eight skin rows and eight eye rows (§ "Skin, eyes and brows"), which is why their
lists are 10, 8 and 8 long. Every one of these options exists on the cartridge
(`every_creation_option_resolves_on_the_cartridge`: all ten face and hair presets of both
sexes resolve to `chara_pc.gp2` parts).

**The per-sex columns.** `+0xda3` selects one of two columns (`+0xda4`/`+0xda5`,
`+0xda6`/`+0xda7`, …, `+0xdae`/`+0xdaf`: preview size, face preset, eye colour, skin tone, hair
preset, hair colour), written by the list widget's update (`ov_009::02188ee8` case 1 sets
`+0xda3` from the sex page's selection). `ov_009::02185634` seeds both columns at start:
preview size 2, face preset 0, hair preset 0 and hair colour 0 for both sexes, skin tone 3 for
both, eye colour 0 for a man and 5 for a woman; the bytes are at overlay file
`0x1640`–`0x167c`. Changing the sex page only switches the column and repaints the model from
it, so a sex you have not edited shows its own defaults and edits stay with their sex. The `0xd95`
mode flag (`ov_009::0218454c`'s third argument) then forces face preset 1 for both, the
woman's hair preset 1, her eye colour 0 and her hair colour 0; **what chooses it** is
**[unknown]**.

Evidence: `build/evidence/v3-character-appearance/creation-tables.txt` (the bytes above,
dumped from `build/rom/overlays/ov_009.bin`) and `ov009-creation-pages.c` (the three
functions); the page table and the size table are
`build/evidence/j5-creation-preview/page-table.txt` (`0e9606227f31`, both decoded from
`build/rom/overlays/ov_009.bin`), the page 9 and page 10 blocks are `page-map-0218742c.c`
(`5c76af16ab3c`) and `preview-02187b34.c` (`4644796ca4e4`), and the keyboard dump is
`keyboard_cm-entries.txt` (`c86280c424da`) with `keyboard-glyphs.txt` (`6ff39e8b0c50`).

**Name.** The entry widget is sized to **eight glyphs**: `*(entry + 0x14) = 8` in
`ov_009::02186e00`, the capacity `ov_003_0215ec90` counts when it appends a glyph and returns
"full" (`3`) on the eighth. The buffer is 0x48 bytes of text (`+8`, `+0x10` = 0x48). The glyph
found for a key is `Font_FindGlyph` (`ov_003::0215ec90`) in the **message font**: the keyboard
is the `me` font's own table (`fi_me.bin`), whose first glyphs are the special keys
`< >` (index 0, the space), `//` (1), `/` (2), `,` (3), `'` (4), `<capslock>` (5), `<shift>`
(6), `<back>` (7), then digits `0`–`9` (8–17), `A`–`Z` (18–43), `a`–`z` (44–69) and the
punctuation and accented letters (`docs/re/font.md`). The save stores **one glyph index per
character** at `+0x140`: `NAME_LEN` = 10 bytes, zero-terminated and zero-padded; the demo save
holds "Adenine" as `12 2f 30 39 34 39 30`
(`build/evidence/v3-character-creation/glyph-roundtrip.txt`). The font's space is glyph 0 (its
string is the markup `< >`), which is also the save field's zero terminator: a stored space would
truncate the name, so the port offers none (the original's key layout with a space is
**[unknown]**).

**Empty name.** `case 10` (the entry widget's OK key) calls `ov_009::02189a4c`, which returns
immediately while the buffer's first byte is zero; the accepted flag `0xd9c & 0x400000` is never
set, so the page does not confirm. The empty name is therefore refused (the port enforces the
same rule).

**The keyboard.** The name page loads a key layout as a plain file: `data/bin/keyboard_cm.bin`
when `+0xd95 == 0` and `data/bin/keyboard_cs.bin` otherwise (`ov_009::02185634` case 3, the
pointers at `0x021863bc`/`0x021863c0`; `data/bin/keyboard_pr.bin` exists too and overlay 9
never names it). The file is 144 tiles of 40 bytes after a 24-byte header, then a table of key
ids and the glyph names they stand for:

| Bytes | Field |
|---|---|
| `+0x00` | constant `0x15080065` (reads as an OBJ/SpriteSet attribute word) |
| `+0x04` | constant `0xffffff54` |
| `+0x08` | key id: 0–6 the control keys (the font's space, `//`, `/`, `,`, `'`, `<capslock>`, `<shift>`), 7–110 the characters in glyph order, 200–232 a second page |
| `+0x0c` | tile x in pixels (0x18–0xd8) |
| `+0x10` | tile y (0x38, 0x40, …, 0x88) |
| `+0x14`, `+0x18` | two sprite/tile indices that advance with the key (their meaning is **[unknown]**) |
| `+0x1c` | observed groups: 0xf the bottom row, 3, 4 and 8 the three key blocks |
| `+0x20`, `+0x24` | further per-key values, 0 or small indices |

Key ids 7 and up are glyph names in order, starting at the space: `" "`, `"1"`…`"0"`,
`"<->"`, `"="`, `"q"`, `"Q"`, `"w"`, `"W"`, … `";"`, `"'"`, `"z"`…`"M"`, `"<,>"`, `"."`,
`"</>"`, then the accented letters and symbols (`"<`a>"`, `"<'a>"`, `"<^a>"`, `"<:a>"`,
`"<ae>"`, … `"<ss>"`, `"<AE>"`, `"<OE>"`, `"<fem>"`, `"<deg>"`, `"<11>"`, `"<wave>"`, `"<hos>"`,
`"<<"`, `"<>>"`, `"<,,>"`, `"<nknk>"`). The list closes with `0xffffffff`. The key ids at or
above 200 index a second page whose glyphs are not resolved: **[unknown]**. The widget that
consumes the ids searches its own glyph records for a byte at `+0xd`
(`ov_003::0215f4a4`), so the ids are glyph indices of the message font, as
`docs/re/font.md` orders it; the port reads none of this and offers the letters, digits and
punctuation it maps.

**The creation defaults and their names.** With both columns seeded as above, the creation's
defaults are **hair 9000 for a man and 9006 for a woman** (item 9006's female model is
`p_h180`), face 9024 / 9021. `HeroLook::new_game` (the `--new-game` default, from
`charapreset.bin`) uses hair 9006 for a man: the preset file's first male entry and overlay 9's
default are not the same value. What triggers the `0xd95` mode flag (the chapter, or creating a
party member rather than the hero) is **[unknown]**.

**[unknown]** — the meaning of page 10's two view vectors and of its second object (the
`chara_pd` model behind `0x7d1`/`0x7d2` and the plain file `0x898` are not resolved to names),
the glyphs of the keyboard's second page (ids ≥ 200), the word list `ov_009::02189a4c` loads
from two files (the name filter), and what `+0xd95` selects.

The port's screen and limits: [`app/character-creation.md`](../app/character-creation.md).

### Not done

- **Weapons and shields** are not drawn (`wpnpos.bin`: placements partly
  inferred, shield absent from the file). The wings and the halo of the winged form are drawn
  by the application, not part of `HeroRig` (`re/mortal-veil.md` § 7: `chara_sub/s023n2.chr` on
  the `chest` bone, `s069.chr` on `head`); the `d_hane` rig named here earlier is not what
  `ov_017::021bdc34` loads.
- **Skin tones, eyes, eyebrows**: the rule is modelled for the face and the arm palette
  (§ "Skin, eyes and brows"); the `kind` of the other body parts, part 4's byte-16 write and
  hair colours stay **[unknown]** (see there).
- Lighting: fixed character light (`app/rendering.md`), not the DS lights.
- Item parts without a model (see above); the party's other members **inside a cutscene** (a
  script places them there, `movement.md` § "The party's companions"); the guest of the scenes
  is drawn (§ The guest); the hero during cutscenes (script `walk`, event scale and camera).

## The party's other members on the field

The party's members behind the leader are drawn from their own save records
(`ov_017::0218f064` builds one character per member; `0x020391ac` moves it,
`movement.md` § "The party's companions"):

- **Look.** `dq9_core::party::Character` keeps the `HeroLook` of the record it was parsed from
  (`HeroLook::from_character`: face and hair items, `+372`/`+373` appearance bits, body build,
  and the worn item bands of the armour, legwear, gloves, footwear and headgear), so a companion
  wears its own equipment and its own face and palette; `HeroRig::build` is the same rig as the
  hero's. The look is read once, by the same parse as the equipment (test
  `a_slot_restores_its_members_in_order_with_held_items_and_bag` asserts the two agree), and
  the rig's face and palette are checked by
  `a_party_member_builds_its_own_face_hair_and_skin` (face 9027 → `p_f007`, hair 9008 →
  `p_h080…`, the face palette recoloured with the member's tone).
- **Placement.** `AnimatedScene::add_companion` builds one rig and instance per member at the
  map load, in party order; `set_companion_world` places it, `set_companion_gait` plays
  `stand`/`run` from the distance it covered (`Gait::from_speed`, `Hero::moved`).
- **The map screen's dots.** `dq9_render::map_screen::Frame` already took one position per
  member; `app/draw.rs::draw_map_screen` now passes the leader's position followed by
  `Party::field::positions()`, so a full party's dots no longer coincide. A party of one
  gives the same single dot as before. No capture of the composite (the batch's `--screenshot`
  renders the field view only): the positions are the test's
  (`build/evidence/v3-party-companions/four-member-trace.txt`, `996109dd0f76`).
- **Capture.** `m01-four-walking.png` (`5343c16b9a17`): the melonDS save's party of four
  walking on `M01`, the three companions in line behind the leader; a party of one is
  byte-identical to the build before the batch (`m01-solo.png`, `1bb6b7def044`).
- **Not done.** The state-2 sub-object reattachment (`ov_017::021917f0`) and the rest of the
  scene formation's phases; its type-9 caller (`Field::check_type9`, `app/map.rs`),
  `PartyField::advance_formation` and the inherited alpha
  (`AnimatedScene::set_companion_alpha`) are wired, but the walk's destination block and the
  `.bmbl`'s `+0x31` extra fields are not carried (`movement.md` § "The party's companions").
  The airborne angle copy and the state-2 mirror of `0x020391ac` are modelled there. Weapons
  and shields as for the hero.

## The guest (cast mode 10 of native 566)

The chapter 2 scenes carry a companion that is **not in the party list**: Ivor, then (chapter 4)
others. Evidence (Ghidra EU, `ov_001`/`ov_017`):

- Trigger action `0xcd` (`Trig_RunAction` case `0x69` of the switch on `code − 100`, `ov_017::021913d0` = `Guest_Start`) takes
  record `arg` of **`data/bin/attnpc.gp2`** (`attnpc_<lang>.bin`: 5 records, `0x24` bytes each in
  memory: `[id, character number, name, …]`, read by `020d3d88`) and starts the guest task
  `ov_017::021c1e6c`, which loads `data/chara_sub/s%03dn.chr` (`s017n.chr` for Ivor: model
  `s017`, motions `stand`, `run`, `step_*`) into **character `0xce`** (`Chara_Get(0xce)`),
  scale `0x10a`. Action `0xcc` (case `0x68`, `ov_017::02191484` = `Guest_Dismiss`) destroys it.
  `ov_017::021a316c` (the cast teardown of an event) also frees `0xce`.
- Mode 10 of native 566 (`ov_001::02160da8`) binds that character to the cast member: with no
  party member accepted by `02061bd8` it uses `0xce`. The member then has the motions of
  `s017n.chr` plus the package the script declares with 567 (`event_lv5/ev01000s017.chr`:
  `talk`).
- Which trigger rules add or dismiss it (`dq9re triggers M01 --with 2210`): the end of `2210`
  and of `2350` add record 1; the end of `2400` and of `22591` dismiss it
  (`0xcd(1)` / `0xcc(1)`; chapter 4: `4080` adds record 2, `24170` and `24596` dismiss
  record 1).
- **Application**: the trigger state does not hold the guest, so `EventPlayer` keeps it
  (`guest`, `event/guest.rs`) and replays the rules of `Event::Ended` (`guest::rules`).
  The report plays each scene at its own story point and gives it the guest the latest rule
  introduced at or before its step (`guest::introduced_by`; **[hypothesis]**: the order of
  the events of one step is not in the data; 2430 to 2450 come before 2400, whose end
  dismisses Ivor). Test
  `the_guest_of_the_party_stands_in_cast_mode_10_and_plays_his_motions`.
- **[unknown]**: the guest's other places (field walking, battles) and what `Guest_LoadTask`
  does with record fields 3 onwards (`+0x10` bits 0–2 go into byte `+0x56b` of the character).

## The map's cast during a scene: native 568 bit `0x20`, the teardown, what a script leaves

**Symptoms** (user report on a hand-played session; `NIGHT` in the captures; no capture of the
original and no melonDS state inside these scenes exist). (1) In the Observatory hall `X01M05`
(the one with the columns) the winged hero talks with Aquila and our port draws two winged
NPCs behind a table that the game does not show; in a second room (a winged NPC with brown hair
and a green and brown outfit beside the hero, a torch, a small tree) the same. The second room
is **[inference]** the entrance `X01M01`: the guard NPC 127 (`n041a`) stands there beside the
hero with exactly that look, by a torch and a tree (`captures/before-guard-1170-f600.png`,
`bf007bf2ee0d`), and `21522`, which plays there, calls the same native 568. (2) In the entrance
an NPC steps aside to let the hero go toward Yggdrasil: ours walks back to his place when the
scene ends, the original's stays aside. (3) Coming down to Angel Falls (`M01`, story 1.2) ours
draws the village's sprite NPCs under the camera that looks down on it, the game only the two
characters who talk. Reproduced with `--event 21596`, `21597`, `21591`, `21522`, `--event 1170`,
`--event 21592 --chapter 1 --step 2 --substep 1`. Evidence in `build/evidence/j4-cast-scenes/`:
contact sheets before/after `captures/sheet-observatory-hall.png` (`d9605085b545`),
`sheet-observatory-entrance-and-guard.png` (`52cb3b459149`), `sheet-angel-falls-arrival.png`
(`64f34db62dca`), `sheet-hall-21591.png` (`d1fdadf9bbf9`); the map NPCs and actors drawn by
tick, `instance-lists-before.txt` (`fb6e0f4b43b1`) and `instance-lists-after.txt`
(`1d6b4fe45bb9`); the tests' output before the fix, `tests-before-fix.txt` (`0a8604fbea0e`).

### How the original draws the map's NPCs

1. **The draw loop.** The field draws the NPC table once a frame (`ov_017::02195bbc` →
   `0x0203de94`, skipped when `Flags04 & 8`). It visits the 32 entries and draws one when action
   `0x7c` has not removed it (flag `0x8000`) **and `NpcTable+0x98 == 0` or the entry's flags have
   `0x10000`**: `0x02040920` draws the `s069` halo object, then the sprite (`0x0203cd74`) or the
   model, and the blob shadow (`0x0208f88c`) follows. (The note of `j4-angel-falls-cast` called
   this loop, by its corpus name `func_0203de84`, "the shadow loop": it is the loop that draws,
   `0x02040920` is called inside its condition.) There is no distance test.
2. **Native 568's bit `0x20`.** The mask accumulates in `E+0xf8`. When the scene is built
   (`ov_001::021539d8`, called by `02154de4` and `02155bb8` once the loads are in: **between the
   prepare entry, 200, and the main entry, 100**) `E+0xf8 & 0x20` does `NpcTable+0x98 |= 2`;
   `ov_001::02154974`, the teardown, clears it. A 568 in a later entry is not read: the 184
   events (every stage) with `0x20` all have it in their prepare entry, 22 of them bind map NPCs.
3. **The entries that keep `0x10000`.** `021539d8` sets it on the sprite entry a mode 3 cast
   member creates (it takes a free slot of the table), and on the NPC entry a mode 4 or mode 5
   member names (`0x0203df88` finds it by id); mode 4 also turns the NPC's model into one of the
   scene's characters (`Object3D+0xd4 |= 1`, which stops the table drawing it, and a `Chara`
   slot), mode 5 flags the sprite. The teardown clears them. So **a scene with `0x20` draws, of
   the map's NPCs, only those its cast binds**; the characters a script loads (native 200) are
   `Chara` objects drawn by their own loop. Scripts use it both ways: they bind an NPC they move
   (`1170`, `14760`) or bind it only to hide it and show their own copy (`3111`, `4000`).
4. **The teardown.** A record whose value 21 has bit 0 or 2 empties the table when the event
   starts (`ov_001::02154f24` → `ov_017::021a316c` → `0x0203cfc4`, which also zeroes the count
   and `+0x98`) and builds the cast again when it ends (`EventTask_Update`): no map NPC is
   drawn in between, and the binding of modes 4 and 5 finds none.

### Observed on the original

`build/evidence/j4-cast-scenes/original-npc-table-states.txt` (`df1efc178c0c`; melonDS states of the main
checkout, read with `dq9re state --peek`): `pro1.ml1` is inside **21500** (event task `+8` =
21500, `+0x50` = `0x4`, the record's value) and `NpcTable+0x98` is **2**: native 568(`0x34`)
of its prepare entry, bit `0x20`. `pro11.ml1` is inside **21520** (record `0x4`) and
`NpcTable+0x98` is **0**: its prepare entry calls 568(`0x14`), no `0x20`. Both maps have an empty
cast at 1.1.1, so the states show the flag, not the draw of a populated table: that part (points
1 and 3) is **read from the code**, not observed, and so is point 4's emptying (the value 21 of
the record is observed, the table is not populated).

### What the symptoms are not (falsified)

| Cause tried | Experiment | Result |
|---|---|---|
| The NPCs are not placed at this story point, or at this time of day | `dq9re cast <map> --chapter 1 --step S --substep U [--night]`: `X01M05` 1.1.1 to 2.1.1, `X01M01` 1.1.1/1.1.2, `M01` 1.2.1/1.2.2, day and night (`build/evidence/j4-cast-scenes/day-night-cast.txt`, `a5cac6c415f7`) | The hall's fifteen sprite NPCs, the entrance's nine and the village's eleven are placed at every point of the scenes, by day and by night. By night NPC 101 of the hall and NPCs 127 and 123 of the entrance lose their halo flag, and three NPCs of the village stand elsewhere (95, 9 and 3); none disappears. Where the time does change a cast it is outside these scenes: `M01` at 1.3.1 has 13 NPCs by day and 6 by night, and at 1.2.1 Aquila (NPC 99) stands in `X01M07` by night only and in `X01M04` by day only. `NIGHT` is the application's default (`--time` without a value) and what the clock reads after the prologue's minutes, not what hides them. The captures before the fix are the same by day (`before-day-21596-f450.png`) and by night. |
| The record sets the cast aside | value 21 of the record (`EventPlace::flags`, asserted in `the_observatory_scenes_draw_no_map_npc_behind_their_actors`) | `21591`, `21592`, `21596`, `21597`: 0, no teardown. `21522` has 4, so it is torn down too. |
| A native or a trigger hides them | `dq9re script <event>`, `dq9re triggers <room> --with <event>` | No action `0x7c`, no 570/201 on an NPC; the only placement hidden in `21596`/`21597` is `(0, 28)`, the star-shaped pool of the hall in the captures, and `21592` moves scenery. |
| The NPCs are culled by distance from the hero or the camera | the draw loop, read | There is none. |
| **Native 568's `0x20`** | code (points 2 and 3), states `pro1`/`pro11`, the data | All of `21522`, `21591`, `21592`, `21596`, `21597` call 568(`0x34`) in their prepare entry. |

### Challenger

An independent challenger tried to refute the rule and confirmed it (scratch
`build/scratch/challenger-cast/scan`, local). It recomputed the scan from the ROM: 518 story
events, **184** with `0x20` in the prepare entry, **22** of them binding map NPCs (16 distinct
scripts and 6 map aliases: `20742`, `20743`, `20744` resolve to `ev20740`, `20746`, `20747`,
`20748` to `ev20745`, on the maps 50201/50301/50401). A wider scan of the 687 archives finds 194,
10 of them in `evl_quest.bin`, and **none** with `0x20` outside a prepare entry. Two caveats it
recorded: the bit-0 teardown path reaches `0x0203cfc4` through `TestFlags00(0x1000)` (the port
keys on the record's value 21), and natives **581/582** write the same mask and are always
redundant with 568's `0x20` in the shipped data (not modelled; no divergence observed). The
zero-table lookup of modes 4/5 in a torn-down scene has no observable effect in the events the
challenger checked (`9310`, `53361`).

### What the application does

`EventPlayer` (`event/scene_cast.rs`) reads the script's events before the scene is built
(`SceneCast::observe`: native 568's masks, the cast members of modes 4 and 5, the first phase
other than the prepare entry) and, when it is built, hides the instances of the map's NPCs
that a scene with `0x20` or a torn-down cast does not bind (`set_cast_aside`: null world scale,
the world kept); `bring_cast_back` puts them back when the scene is over or another begins, and
a cast rebuild (action `0x8d`, the end of a torn-down event) or a map load forgets them.
`present` does not move an NPC the scene keeps aside. A bound NPC is never hidden by the rule,
also in a torn-down scene (`9310`, above). Tests (`event/cast_rom_tests.rs`, all failing
before): `the_observatory_scenes_draw_no_map_npc_behind_their_actors` (`21522`, `21591`,
`21596`, `21597`, day and night), `the_angel_falls_arrival_draws_the_two_speakers_and_no_village_npc`
(`21592`), `a_scene_keeps_drawn_the_map_npcs_it_binds` (`14760`),
`a_scene_that_sets_the_cast_aside_draws_no_map_npc` (`3090`, no `0x20`, record `0x141`).
The coverage report is untouched: `--events-report` for the stages 1 to 19 prints the same 511
rows before and after (266 complete, 217 partial, 9 stopped, same step counts;
`events-report-before.txt` and `events-report-after.txt`, `a778fc5924dc`), and the 972
checkpoints of the pilot's route to 2750 keep their pinned digest (`route-test-after.txt`).

### What a scene leaves behind (the guard of `1170`)

`1170` (`X01M01`, "Then you may pass") binds NPC 127 (cast mode 5) and walks him by a path to
`(3.72, 11.25, 16.87)`; the application put him back at `(0.68, 11.36, 17.56)` when the scene
ended (`EventPlayer::restore_npcs` reset every NPC to the pose it had at the scene's start).
The original keeps what the script did: a bound slot **is** the NPC's object, and the teardown
(`ov_001::02154974`) only clears `0x10000` on the entry (mode 4: also the `Chara` slot and
`Object3D+0xd4 & 1`); nothing restores a position, an angle or the hidden flag a native 570 set.
Alternatives falsified: a native 575 on a placement (575 moves map placements, scenery; the
guard is moved by a path on his slot), the snapshot `kept_cast` (record value 21 of `1170` is
`0x40`: neither bit 0 nor bit 2, no snapshot), a hidden NPC whose copy stays (`1170` loads no
model: "0 models to load"). The map's own placement script agrees: from 1.1.2, where the end of
`1170` advances the story (`0x84(0, 1, 1, 2)`, no `0x8d`), `dq9re cast X01M01 --chapter 1
--step 1 --substep 2` places NPC 127 at exactly that point, angle 0 (the script's last
`RotateTo`), 3.72 units from his 1.1.1 place. Application: `restore_npcs` is gone; the scene
only gives back the NPCs it set aside. Test `an_npc_the_scene_moves_aside_stays_aside` (before:
the guard back at his place); the same fix keeps a scripted hide (`SlotVisible 0` on a bound
NPC) until a cast rebuild, as the object's flag does: `stable_pickups_hide_each_pile_and_the_scene_keeps_them_hidden`
now runs the rebuild `1340`'s end asks for (`0x8d`) before it looks for the stablemaster the
scene hid.

A second defect of the same reset: the scene's node for a **sprite** NPC started at angle 0 (a
sprite's instance matrix is a translation; the angle it faces lives in its sheet,
`set_npc_angle` — a conversation holds it through `turn_npc`/`release_npc`,
`docs/re/dialogue.md` § "Turned to the hero") and `present` wrote that angle back every tick, so after any scene every NPC
it left alone faced down (`1170`: NPCs 143, 141, 140 and 126 to 123 went from 1.57 or 4.71 to
0; `tests-before-fix.txt`). `seed` now starts the node at the sheet's angle. Test
`the_sprite_npcs_a_scene_leaves_alone_keep_the_angle_they_face`.

### Not modelled

- The delay between the start of a torn-down event and the scene's construction (the prepare
  entry, 2 to 18 updates): the map's NPCs stay drawn until then, the original empties the table
  at the start, under a fade nothing here plays.
- Mask bit `0x1` (`Flags04 |= 8`, which skips the whole NPC draw, bound entries included;
  `24170`, `11610`, `20834`, `20960`, `20986`, `20989`), `0x2` (`Flags04 |= 0x10`) and `0x8`
  (`Flags04 |= 0x400`): effect on the NPCs unread or not modelled. `ov_017::021a1284` and
  `ov_017::021b1564` set `NpcTable+0x98 |= 1` around the tasks that take the screen (draw
  only the flagged entries and the sprites' texture staging stops), role **[unknown]**.
- The conversation list (`Talk`) keeps the placement's position of an NPC a scene moved:
  `Talk_NearestNpc` reads the object's position for an NPC without a zone (`dialogue.md`). The
  conversation's turn is not affected: `AnimatedScene::turn_npc_toward` aims from the position
  the scene draws the NPC at, like `func_020338d4`.
- The palette a script gives a map NPC (native 238) is reset when the scene ends; whether the
  object keeps it is **[unknown]**.
- A hidden NPC's pose is lost (a null scale has no position): a later scene cannot show it
  again before a cast rebuild (`seed` skips it).

## A model a script loads: default motion and the map's copy (Ivor, event 21592)

**Symptom** (user report, Angel Falls arrival): Ivor first shows in a T-pose, then there are two
of him, one playing the conversation. Reproduced on `--event 21592` (story 1.2, `M01`):
`build/evidence/j4-angel-falls-cast/ivor-before-sheet.png` (frames 900 and 1100 T-pose, 1500 on
two heads) against `ivor-after-sheet.png`.

- **T-pose.** `21592` loads `chara_sub/s017.chr` with native 200 and plays nothing on it until
  `okr_in` at tick 1500; the actor was drawn at tick 60 with no clip, which is the
  model's bind pose. The game does not do that: `StbNat_LoadCharacterModel`
  (`ov_001::0215b72c`) ends each load with `Object3D::MaybeSetBCFGAnimation(obj, 0, 0)`
  (`0x020370b0`: record 0 of the first animation package, `BCFG::GetAnimationRecord`
  `0x020347c4`, and native 229 `0215bb3c` and the scene's 567 loads, `ov_001::021539d8`, do the
  same). `LoadFromCHRArchive` appends further packages at the tail
  (`AnimationPackageListInsert`, `0x02037814`), so record 0 stays the model's own: `stand` for
  `s017` and `s064` (`dq9re chr`). `EventPlayer::prepare` now starts it
  (`AnimatedScene::play_default_motion`).
- **Duplicate.** Not the party guest (it is added at the end of `2210`, the scene is `21592` at
  1.2). The scene loads its own Ivor at `(5.24, -1.05, 1.83)` while the map's NPC 7 (`s017`,
  `(5.47, -1.05, 1.74)`, `stand`) is in the cast at 1.2.1..1.2.2 (`dq9re cast M01 --chapter 1
  --step 2`). **Cause: the scene draws no map NPC at all** (native 568's bit `0x20`, § "The map's
  cast during a scene"): NPC 7 is one of the eleven the village's cast has, and none is drawn
  while the scene plays; the second speaker (`s064`) stands beside the sprite NPC 8 (`n001a`)
  for the same reason, and the earlier note's "not covered" case is covered. Before this the
  application hid the map NPCs drawn with the same model data as a script's model
  (a rule since removed with its helpers) and guessed that the
  original hid NPC 7 some way it had not found; the rule is the exact one now, the guess is
  removed. Of the 58 scenes whose script loads a model equal to a map NPC's, 53 are scenes with
  `0x20` or a torn-down cast; of the five others `4000` and `13700` bind the map's copy (cast
  mode 4) and hide it themselves, `2250` loads the party guest, and `14670` and `14740` are played
  by the report at a story point where the map has the NPC, **[hypothesis]** which the game's own
  point does not. Falsified alternatives: the guest (absent at 1.2), natives 574/575 (the scene
  moves placements 31 and 24, which are scenery `M01M0004`/`M01M0001`).
  Test `the_arrival_scene_of_angel_falls_draws_one_ivor_standing_from_his_first_frame` (before:
  `tick 6: 2 Ivors are drawn`) still holds: one Ivor, the scene's.

**Effect models and billboards (the benevolessence, user report "almost invisible, does not face
the camera"): fixed by `j4-benevolessence`.** The cause was in `nds_rom::g3d::Geometry`, which
dropped the billboard flag at the matrix-stack commands; the experiment, the fix and the
scenes covered are in `docs/re/g3d.md` § Billboards and `docs/app/events.md`. **[unknown]**
still: which scene shows the benevolessence itself (22159): 21510's sparkle (`ev010100400`),
the 21595 orb, or the effects of 1330 and 1340. The user's confirmation is pending.

## Faces hung on a bone (Aquila, event 21507)

**Symptom** (user report: Aquila "runs toward the monsters" and "her head is duplicated"): in the
prologue flight of `ev21507` (`--event 21507 --frame 1980..2030`) Aquila's face shows twice, one
face above the other, under a single bald head.

**What is drawn.** `chara_sub/s019.chr` is the body (16 bones, one `head` mesh with the default
face). The script loads `chara_sub/s019f01.chr` (native 200, character −17): **a 20-vertex face
decal** (one object, one texture `s019_00_f01`, skin and an expression) and hangs it on Aquila's
`head` bone with native 235 (`AttachBone { child: 17, parent: 10, "head" }`, the `f01`…`f08`
archives are the expressions). Checked on the ROM: the decal's vertices (bone space,
`up_scale` 1) cover `y 0.27..4.59`, `z 1.33..2.64`, the head mesh's front is at `z 2.61` above the
bone: at rest the decal lies on the face, which is why a still frame (`f1750`) looks right.

**Cause (falsified both ways).**

- Hiding only the decal removes the duplicate:
  `build/evidence/j4-aquila-bug/ev21507hid-f2000.png` (`ac9089b1fed8`) against the same frame
  with it, `ev21507nor-f2000.png` (`b342feb604aa`).
- The head bone and the head mesh agree at every frame of every motion of the archive set
  (`udegumi`, `yoko`, `cut_22`, `cut_24`, `cut_26`, `cut_27`: bone × (0, 3.2, 0) equals the
  centroid of the head vertices to 0.1 model unit), so the decal is not on a wrong bone.
- The cutscene is presented *before* `AnimatedScene::step` (`App::step_event`, `report::step_frame`:
  `EventPlayer::step` → `runtime.step`): the decal's world was built from `actor_bone`, the
  bone of the **current** clip frame, while the vertices drawn were evaluated one tick later.
  The `cut_22…cut_27` motions carry the flight in the root (x +12, y −5.8, z +7 model units per
  frame, 0.25 frame per tick): one tick of lag is 3.7 model units, the displacement of the second
  face. A slow motion hides it, the flight does not.
- The same test with the lag put back fails at the first tick the head moves
  (`a_face_on_the_head_bone_is_placed_with_the_pose_drawn_in_the_same_tick`, tick 1540: the face is
  1e-3 away from the drawn head; the capture shows the rest).

A second, shorter lag: nodes were presented in `Target` order and the decal (`Model(-17)`) comes
before Aquila (`Model(-10)`), so on the tick a motion started (`cut_22 → cut_23 → …`) the decal
read the bone of the **previous** motion for one frame, hundreds of model units away
(the root of `cut_24` sits at z ≈ 550). Without the parents-first order the same test fails at
tick 1540.

**Fix.** `AnimatedScene::{actor_bone_next, hero_bone_next}` return the bone of the pose the next
step draws (`Clip::stepped`, the pure form of `Clip::advance`); `EventPlayer::attachment_base` uses
them, and `present` serves the nodes parents first (`attachment_depth`). Result:
`build/evidence/j4-aquila-bug/before-after-21507-f1980-f2000-f2020.png` (`18c09a0ca524`, top row
before, bottom row after; the fixed frame 2000 is `ev21507fix-f2000.png`, `ea0dc6795c31`).

**Not changed (listed, not hidden).**

- Bone **cameras** (natives 552, 572) read `actor_bone` of the current frame too, so they sit one
  tick behind the models they film. No visible defect was observed, so they are left as they
  are **[hypothesis]**: the same order mismatch applies.
- In the same flight the hero shows **two halos** (frames 2180–2260). One is the hero model's own
  ring (`chara_pc.gp2` carries an `angelring02` material, contrary to the note in `stb-natives.md`
  on 809), the other is `chara_sub/s069.chr` hung on the hero's `head` by the script. At rest they
  coincide. Measured after the fix, the two ring centres agree to 2e-4 on even ticks and differ by
  0.82 world unit (the step of the hero's node position) on odd ticks: the node pose the
  attachment read is one 30 Hz script step behind the hero position of the same tick. The cause
  of that offset between `present`'s snapshot and the hero position is **[unknown]** and not
  fixed here; whether the original draws both rings is **[unknown]**.
- `ev21593`/`ev21595` draw Aquila's face blank (`chara_sub/s019n.chr`, no `s019f0N` decal loaded):
  not investigated.

## Checks

- **RAM (melonDS)**: `cargo dq9re cast --state build/melonds/demo.ml1` (map 109 `C01M09`,
  story 19.2.1, night, quest 4 completed): 2 NPCs, `n016a` (25, block) then `n002a` (10, type
  14), identical to the table in RAM: order, id, kind, byte 3, name, map, position,
  angle, motion byte, counter (`0x3d`, `0x21`), quest, flags; sprite position and angle
  too, except the height put on the ground (0.350 → 0.349, 0.100 → 0.099). Same result
  on `before.ml1`, `field.ml1`, `moved.ml1`.
- **ROM** (`crates/dq9-formats/tests/real_rom.rs`):
  - `character_archives_read_by_role`: 2,683 `.chr` read, 1,910 models, 2,511 tables,
    6,466 motions of which 3,782 with files; in `chara_sub`, 1,055 motions of which 626
    without files (`step_*`) and 7 animations that no motion names; no name longer than
    15 characters; 601 monsters (`.cchr` of `enemy.gp2`) with model and table;
  - `casts_resolve_to_existing_archives`: 508 maps with a `.npc` archive, at the start of
    each of the 19 chapters, by day and by night (19,304 casts, 36,170 NPCs: 21,167
    sprites, 2,511 models, 370 monsters, 12,122 without a body): every sheet, archive or
    member exists and reads (238 distinct); no read of a never-written field; C01M09 in
    the `demo.ml1` state gives the nodes seen in RAM.
- **Hero**: `hero_parts_resolve` (`dq9-formats`, 28 face and hair items × 2 genders
  resolved to existing parts, complete starting outfit) and `hero_model_follows_its_gait`
  (`dq9-render`, assembled model, deterministic, motion according to gait); scale compared with
  the `demo.ml1` RAM (see "The hero").

## Unknown

- Field 4 of `npc.bin` (`+3`); types 12, 16, 18, 20; exact meaning of flags `+0xc` (64,
  4096) and of modes 7–10 (movement: `ov_017`, not read).
- NPC behaviour after loading (wandering, paths, looking at the hero) and what
  changes their motion afterwards (`stand`/`walk`).
- Visitors of `R0*` maps (`0x02064e98`); in the NPC snapshot, the movement
  bits, the `0x40000` mask, the `+0x7e7e` jump and the non-event writers.
- The `.spr` format (wiki Sprites) and the camera angle subtracted by `0x0203cbe8`.
