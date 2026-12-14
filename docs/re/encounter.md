# Roaming monsters and the encounter they start

Implementation: `crates/dq9-core/src/encounter.rs` and `encounter/{tables, graph, pick, roamer}.rs`;
real-ROM checks `crates/dq9-core/tests/encounter_rom.rs`. Data: `encfld.bin`, `encbtl.bin`,
`fld_mondata.bin` (`battle-data.md`), `encmons.bin`, and `data/pack_lv5/path.gp2` (new).

**Status of the evidence.** The rules below are a reading of the code (Ghidra, EU addresses;
overlay addresses are the USA's, `external-resources.md`), checked against the ROM tables where a
count is given, **and since 2026-11-10 against the roamer objects of the original in RAM**: states
of `F02` (Western Stornway Region) taken from `demo.sav` by real key presses in melonDS
(`scripts/melonds-field.ps1`, `melonds-state.md` § "Field states"), with every spawn, state change
and contact logged frame by frame. Two independent sets of runs are read: the author's (`F02`, 257
spawns, four phases) and a challenger's with other seeds and the second map (`F02`: 202, 222 and
100 spawns; `F38`: 388, 56 and 22; report in `build/evidence/j4-roaming-challenge/report.md`,
local). Each claim's verdict, its evidence and the command that reproduces it are in the last
section, **"Claims checked"**; a statement in the body that is not repeated there is still a
reading of the code.

Cross-check, added 2026-11-17: the [DQ9 Encyclopedia](https://dq9encyclopedia.com/en/guide/the-games-randomness-for-speedrunners)
describes the same spawn loop (node linked to the hero's, the node most in front picked without
a roll, the 5- and 10-unit distances, the 3.5-unit party block, the twelve-monster cap, the
frames that roll nothing — the community's "stop spots"), which table rolls the species, the
group make-up and the pre-emptive strike, and the battle's ~153 KB monster memory that drops a
species that no longer fits with every species after it. No license: facts only, never copied,
and **[hypothesis]** here until re-checked on our ROM (`external-resources.md`).

Audited 2026-11-17 in [`encyclopedia-audit.md`](encyclopedia-audit.md). The spawn loop, the 5- and
10-unit distances, the no-roll stop spots, the twelve-object cap, the species on table A, the
company on table B, the pre-emptive strike on table A (with the +10 of a turned back and the
2 % + deftness/20) and the 25-unit vanish all **agree**. Three verdicts differed from the page;
the party block is now modelled. The 3.5-unit block is tested against **every party member and
the spawn point** (`0x02073e0c`, read: `build/evidence/j4-encyclopedia-audit/ghidra-spawn-point-test.txt`,
`d95f141a2a59`), which `StepInput::party` now does (step 7; a party of one is unchanged); the
company's order is shuffled **on land too** (the coin and the six
permutations of `0x020e8e3c` are drawn inside `0x0209afe4`,
`build/evidence/j4-encyclopedia-audit/ghidra-company.txt`, `2e7ef7fd4150`), so the page's "the group
touched stays first" is wrong and this model right; and the battle's memory of species is **not
implemented** (no address cited, **[hypothesis]** that chapter 2's groups fit). The page's Hoimi
counts at a battle's start (**[unknown]**) are not measured against our draw order.


Names are the USA decompilation's `func_xxxxxxxx` (USA address; EU is +`0x10` in the ARM9
module). Object fields are offsets of the 0x198-byte monster object.

## Where the monsters live

`func_02027ca4` returns the **map slot array**: four slots of `0x318` bytes (`+0` map id,
`+2` flags: low two bits the slot's group, bit 2 in use, bit 3 loaded; `+6` spawned count, `+8` the
spawn timer in ms, `+0xc` "has a graph", `+0x18` the spawn graph, `+0x44` the model list,
`+0x60` the `encfld` zones, `+0x124` the `encbtl` zones, `+0x2f8`/`+0x304` the name records
and `fld_mondata` records of the map's monsters). Each slot owns twelve monster objects,
`GameState` objects `0x70 + 12 × group + i` (`func_02028a54`). A free object has `+2 < 0`.

`ov_017::021b478c` → `021b498c` → `021b4a88` → `021b4dc8` → `021b4f48` → `021b5070` → `021b5250` →
`021b5348` → `021b5458` → `021b5648` is the loader chain (one background load per state):

| state | file | read by |
|---:|---|---|
| 0, 1 | `data/pack_lv5/path.gp2` member `<code>P00.bin` (code of 5 characters or less) or `<code>.bin` with the 4th character replaced by `P` (`D01M02` → `D01P02.bin`) | `021b498c`: the **spawn graph** |
| 3 | `data/prm/encmons.bin` | `021b4dc8`, handler `0x0209bee8`: per map, up to 12 monster numbers (two per value) = the **model list** to load |
| 4 | `data/prm/encfld.bin` | `021b4f48` → `0x0209bca8`, handlers `0x0209ba2c`…`0x0209bb7c` |
| 5 | `data/prm/encbtl.bin` | `021b5070` |
| 6 | `data/prm/mons_dmy.bin` | `021b5250` |
| 7 | `data/prm/fld_mondata.bin` | `021b5348` → `0x0206ee90` |
| 8 | `data/prm/mon_moddata.nat` | `021b5458` |

`encmons.bin` (209 records of tag `0x66`: map id, a story range, then monster numbers packed two to a
value: `F01` = 1, 57, 56, 32, 23, 63) is **not a zone table**: it is the list of models to load. `021b5648` is
reached for **grottos only** (it spawns one monster at a fixed point); `021d46a4` and
`021a23e4`'s callers are the multiplayer sync and the monster-lure item. The roamers of a field
are spawned by one function: `0x020733e8` (the `Zone3D`-slot method, called each update).

## (a) Which zone applies where — the answer

The `encfld` zone is **not chosen by position**. A zone is picked **at each spawn**, from two
things of the spawn point and one of the clock (`func_02073ec4`, EU `0x02073ed4`):

1. **the hour** (`GameState::GetTimeOfDay`, night 0, morning 1, day 2, evening 3, `lighting.md`): a zone
   of kind 0 (zone word bits 0–2) is eligible when it is **not night**, kind 1 **only at night**, kind 2 always;
2. **the spawn node's mask** (byte `+1` of the graph node): among the eligible zones, those whose
   **region mask** (word bits 13–20, `(word & 0x1fffff) >> 13`) is 0 or shares a bit with the node's mask
   are preferred; with none, any eligible zone. One is drawn with `func_02032370` (`rand`).

(The wiki's "not established" and its ruled-out candidates — collision attribute, night pieces, the
`0x69` record's other values — are consistent: none of them is read. `Time-Of-Day.md` already
gave the hour part.) The monster is drawn in the zone by **weight** (`func_02073fdc`: bits 12–14,
cumulative, one `rand` draw). Zone word bits 21–24 are a **wait**: the zone spawns only when the
map's timer holds at least `(7 − n) × 1000` ms (`n` = 7: every second). Bits 10–12 are the
**party limit** of a battle fought there (5 when the zone is missing; `0x0209afe4`).

At battle time the zone is chosen again (`func_0209bdc8`, EU `0x0209bdd8`) with the hour and the
**ground's region mask** (`func_02099a68`: the stage code under the party looked up in the map
list; bits 2–5 of byte `+0xe` give `v`, mask `1 << v`, 0 for `v = 8`; an unlisted stage gives 0
and no zone): the first zone of the right kind **sharing a bit** with it; none → the roamer's own zone.

`F01`'s three zones: 12 (kind 0, by day), 14 (kind 1, by night), 15 (kind 2, always) — the old
"pair" is day/night. **Confirmed on `F02` and `F38`** (≈1,250 spawns over seven runs, 0 violations):
see "Claims checked", (a).

## (b) Spawn (`0x020733e8`, called for the current map each update)

Single player; time in ms (`GameState::GetTrueDeltaTime`: 33 ms at 30 Hz, **50 ms when an update
runs long**, both measured in the field runs):

0. **Nothing spawns until the party has stepped once since the map was entered**
   (**[hypothesis]**: on a fresh `F02` arrival nothing spawned for 40 s of standing, and the first
   spawn came 2 frames after the first position change, although the slot's timer was already past
   40 s; the cause is **[unknown]**, `+0x160` below is compatible. The model keeps it as
   `Roamers::stepped`). No other rule depends on the party standing.
1. `timer += dt`; stop unless `timer ≥ 1000` (the timer is *kept* when a later check fails; reset to 0
   on a spawn). The map needs a graph, a free object, and not the story flag range of
   `0x02073d54` (not modelled).
2. Count the map's visible roamers in the box `±0xf000` (x, z), `−0x800…+0x1800` (y) around the
   leader: **three or more → no spawn**.
3. The leader's node (`Object+0xb8`, an index) must exist and have links.
4. **Candidates**: the free nodes linked to it (a node is taken when a visible roamer's node has its id,
   `0x02073d68`), plus the leader's own node when it is more than `0x5000` (5.0) away and free.
5. **Pick**: the candidate with the greatest dot product (> 0) between the leader's facing
   `(sin θ, 0, cos θ)` and the unit vector leader → node (y included): **ahead of the party**. None ahead →
   `rand() % count` (the C `rand`); no candidate → no spawn.
6. If the node is farther than `0x5000`… precisely when it is not the leader's node and more than `0xa000`
   (10.0) away, the position is brought **onto the segment node–leader's node, inside the circle of radius
   10 around the leader**: `d` = distance of the leader to the segment (`func_02031468`), fail if `d > 0x9fff`;
   half-chord `√(1 − (d/10)²) × 10`; if above 5.0 the point is `closest + dir × min(|node − closest|, chord)`.
7. Reject when the point is within `0x3800` (3.5) of **any party member**, or a visible roamer
   lies in `±(0x3000, 0x5000, 0x3000)` of it, or the node's flag byte has bit 1. The member test
   is `func_02073dfc` (`0x02073e0c`, called from the tick `0x020733e8`;
   `build/evidence/j4-encyclopedia-audit/ghidra-spawn-point-test.txt`, `d95f141a2a59`, with the
   caller and the placement in `build/evidence/j4-spawn-block/ghidra-spawn-tick.txt`
   `553f98e577ea` and `ghidra-party-place.txt` `8dbaa33c96ed`): it
   loops over the four party slots (`GetPartyMemberByIndex(0..=3)`, which returns object `0..3`
   only when it exists and carries flag `0x800`), skips a missing object, and compares the
   point's map with the member's. `param_1` is the map slot: `*param_1` is its map id (`+0`),
   `param_1 + 0xc` its graph (`+0x18`) and `param_1 + 4` its timer; a member's map is its
   `Object3D::GetField06`, i.e. the map `Object_Place` (`0x020399c0`) placed it on. A member
   whose `+0x15c` is not `-1` uses that map instead, and — for the leader, or a member with flag
   `0x1000` — its `+0x160` vector as the position (`+0x44` otherwise); the writer of that pair
   is **[unknown]**. The field guest is **not** one of the slots: it is character `0xce`,
   outside `0..3`, and `Party_Place` (`ov_017::0219c598`) places it at the party's own point
   anyway. Model: `StepInput::party` holds the other members placed on the map (leader
   excluded) and every one is tested at `SPAWN_BLOCK_REACH`; a party of one is the old test.
8. **Zone** by (a) with the node's mask, **wait check** `(7 − n) × 1000 ≤ timer`, then the **monster**
   by weight. At most one attempt per update for a party of one (a second pass excludes the leader and fails).
9. Spawn (`ov_017::021a2128`): the object at the point (height from `Zone3D_GroundHeight`), facing
   the leader, scale `0x10a × size` (size = the `encfld` second value: float × 4096 or integer << 12, 0 = 1.0),
   collision radius `name.radius << 2`, height `name.height`, node `+0xb8` = the node's index, `+0x164` its
   id, **state 0**.
10. **Despawn** (`ov_017::021a1ad0`): a roamer more than `0x19000` away on any axis from every party
    member is hidden, except those in a fight (states 8, 9). **No respawn timer other than the 1 s tick**; at most
    twelve per map.

The graph: tagged table, `0x68` the node capacity, `0x64` a node (id, mask, x, y, z as floats, kept as
integer world units), `0x65` an edge, `0x66` a chain of ids, `0x67` a run `a..b`; links are built in edge
order (`0x02028214`). `F01P00.bin`: 79 nodes (masks 1 and 2), 139 edges; the Hexagon floors
`D01P02`–`D01P04` 14–23 nodes. `S01M01`, `D01M01`, `D01M05` have no `encfld` group: nothing spawns.
**Night/day**: only through the zone kind. No other time test.

## (c) Roamer movement (EU `0x02076b68`, USA `func_02076b58`; update tables `0x020e893c`/`0x020e89a4`)

Each update: `state_ms += dt` (`+0x14c`), `awake_ms += dt` unless state 0 (`+0x154`), notice test, then the
state's update. `fld_mondata` value 3 is **five 3-bit fields** (`0x020795f8`): wander `+0x138`
(bits 0–2, forced 0 when the walk class is 0), walk class `+0x139` (3–5: speed 0, `0x9a`, `0xe6`, `0x1c2`),
vision `+0x13a` (6–8), flee type `+0x13b` (9–11), attack type `+0x13c` (12–14). **Value 4 is not a speed**:
`func_02077a20` returns it ×4096 as the monster's *size* in the touch radius (below). Values 1 and 2
are stored as a **byte** (`+0x140`) and a signed byte (`+0x144`): the run-away test compares `+0x140` with 99
and −99, and −99 never matches a byte, so metal monsters have no special flee test **[hypothesis]**.

| state | meaning | rule |
|---:|---|---|
| 0 | appearing | waits 1001 ms, then 1 |
| 1 | standing | after 4001 ms in the state (and not waiting for a standing leader): wander type 0 stays; 2 picks a node and **blinks** (3); 1, 3, 4, 5 pick a node and walk (2) |
| 2 | walking to node `+0x164` | heading to the node; arrives within 1.0 (xz) → ground, state 1; a wall → state 1 |
| 3 | blink | fade out 250 ms, move to the node, fade in, state 1 |
| 4 | chase | faces the leader at speed `0x1c2`, turn `0x97`; gives up at 30.0 (`0x7800`), or touches |
| 5 | dash | runs at the point 10.0 ahead of the leader (taken on entering); ends within 1.5 |
| 6 | flee | runs 10.0 away, state 1 |
| 7 | vanish | walks 5.0 away, fades out in 125 ms, gone |
| 8 / 9 | touched / the one fought | stands, faces the party |
| 10 | noticed | after 226 ms decides |
| 11 / 12 | defeated / startled | fade out / stands 3 s then resumes wandering |

**Notice** (`0x020790bc`, states 1 and 2, awake ≥ 2000 ms): vision 1 / 2 = within 3.5 / 7.5 units and within
`cos > 0xb50/4096` (45°) of its heading; 3 / 4 = all round within 3.5 / 7.5. **Decision** (state 10):
`3 × (attack + defence)` of the monster less than the leader's (`+0x34 + +0x36` of its battle data, an input
here) and level byte ≠ 99 → **flee** by type (0 startle, 1 flee, 2 vanish, 3 either by the parity of `rand`);
otherwise **attack** by type (0 dash, 1 chase, 2 flee/vanish by parity). Wander node choice
(`0x02078e70`): the linked nodes whose mask is 0 or shares a bit with the zone's, not taken; one by
`rand() % n`; first stand: its own node if free.

## (d) Contact (`ov_017::02196430`, per frame, `02196fc8` the distance test)

For the twelve objects in slot order, a visible, fully opaque (alpha 31) roamer not in the four-id
"recent" list (`+0x44b8`) and past state 0 is **touched** when the leader's centre is within
`(size/2) × (scale × 15) >> 12` (rounded; `scale` = the object's scale, `size` = value 4 × 4096 as above) plus **half the leader's
radius** (`0x1000 >> 1`) on x, on z and in distance, and not on it. The first touched stops the loop; the roamer goes
to state 8 facing the leader. The facing test measures `|signed(facing, atan2(bearing))|` against the float
**`0x460cbe66` = 9007.6**: the engine's angles are `fx32` radians (π = `0x3244`), so this is **0.7 π
(126°)**, not the wiki's 49.48° (a reading in 65536ths). A monster whose bearing to the leader is
more than that off its heading has its **back turned** (case 1); else a leader whose own heading is more than that
off the bearing to the monster is **caught from behind** (case 2); else face to face (0).

**Surprise roll** (`ov_017::021970a0`, draws: the C `rand` through `func_02032370(100)`): with `D` = the highest deftness
(`+4 & 0x3ff` of the party member record, the record `Character::fighter` returns while
`0x02053c6c` succeeds and the member is alive) the party wins when the draw is below `int(2.0 + D × 0.05 (+10 if case 1))`
(not asked in case 2), then the monsters when below `int(2.0 (+10 if case 2))` (not asked in case 1): two draws face to face
when the first misses. The two floats are `0x021971bc` = 10.0 and `0x021971c0` = 0.05 in the ROM, and the
2.0 is the literal `0x40000000`; the sum is truncated by `_ffix` (the integer compare). Monsters 38–40 never
surprise (`0x021d6438`: bytes 38, 39, 40). The result becomes the opening
(`[battle+0x8e49]`, `ov_017::021b848c`): 1 party first, 2 monsters first.
Tests: `the_facing_case_tests_the_monster_then_the_party` (three cases, the order, and the
9007/9008 boundary on both sides) and `surprise_roll_draws_are_the_partys_first` (the manual
two-draw sequence reproduced on 64 seeds: `rand_below(100)` for the party, then for the
monsters only when the first missed).

### The four-id recent list (`+0x44b8`)

Four `u16` at `GameResources + 0x44b8` and a cursor byte at `+0x44c0` — a **ring**, not a queue:

| what | function (EU) | rule |
|---|---|---|
| clear | `ov_017::021972cc` | all four to 0 and the cursor to 0; the corpus shows its only callers `021c35ac` and `021c36a0`, routines that also reset the scene, but not *their* caller (**[hypothesis]**: the field entry) |
| insert | `ov_017::021972f8` | `list[cursor] = id; cursor = (cursor + 1) & 3` — the fifth id overwrites the first, nothing is shifted or reordered |
| remove | `ov_017::02197324` | the entry that names the id becomes 0 |
| test | `ov_017::0219735c` | is the id one of the four |

Its only writer is `ov_017::021c530c` — **field message type 61**, the handler table
`0x021d7f98 + 61 × 4`, run by the field message pump `ov_017::021d48f0` (`func_0205e41c` pops,
`func_0205e830` gates the type). The message is posted by `ov_017::021c5284` from
`ov_017::021b7284`, which the battle task calls on its first update (`ov_017::021b790c`), with the
task's battle number (`+0x24`) in its first half-word: for a contact that is the roamer's `+0x16a`
id (`Field_CheckEncounter` fills the request's `+4` with it), for a scripted `0x78` battle it is
`arg + 0x8005`. The call is inside `if (1 < *(byte *)(Zone3D + 0x100d))` (`ov_017.c` 31886/31903):
in the single-player capture `Zone3D+0x100d` is 0 and the ring stays `{0, 0, 0, 0}` with cursor 0
from the contact through the battle and both exits (§ (d3)). The insert path is therefore the
multiplayer path; in single player the ring is empty and the encounter check's `0219735c` is a
no-op. The handler inserts the id **if it is absent** (both of its call sites test `0219735c`
first, so the cursor does not move for a repeat) and binds the party members' `+0x1b2` to it.

Its only remover is `ov_017::021c8c44` — **field message type 83**, posted at the battle's exit
(`ov_000::021688dc`) with the same id, so when message 61 was posted the id is in the list from
the battle's start to its end (the exit posts 83 only when `func_0202b7d8` is nonzero, and a
field entry's clear also empties it). The encounter check (`ov_017::02196430`) reads it with
`0219735c` and skips a roamer whose `+0x16a` matches, as does the message-61 handler itself.

## (d2) The end of the fight

`ov_000::021688dc` (the battle overlay's exit) finds the roamer by the battle's id
(`ov_017::021a278c`, which scans the 48 objects `0x70…0x9f` for `+0x16a`) and asks
`ov_000::02163c80(param_1, 0)`. Read from the code (`ov_000.c:11921`–`11968`; the EU overlay
address, disassembled at `0x02163c80`), it returns 1 only when all three hold:

1. **No living member of the party / of the battle mask** — with argument 0,
   `func_02086b98(GameState_Party)` returns 1 when none of the active party order
   (`GameState+0x397c`/`+0x3980` = `GameState_Party+0xf78`/`+0xf7c`, the save's party list) has
   flag `0x100` (`func_0200ff1c`) and a clear bit 0 of `+0x130`: the whole active party is down
   (the same helper `0x0209c140` and `0x0201bdac` use as the wipe test). With argument 1
   (`ov_023::021f4c04`, the session defeat path) it instead loops the four slots of the **battle
   party mask** and needs no combatant there alive (`GetCombatantByIndex` with `func_02010088`
   = 0 means alive; flag `0x80` objects).
2. **A living party member outside the battle** — `bVar8` becomes false when some slot 0..3 is
   a party member (`GetPartyMemberByIndex`, flag `0x800`), alive (bit 0 of `+0x130` clear) and its
   bit is **clear in the battle party mask** (`func_020a35e0(request, i)` = 0; the mask is byte
   `request+0x34`, bits set by `func_020a35cc`).
3. **The request's `+0x24` or `+0x25` is nonzero** — the grotto-boss battle markers, not an
   escape: `ov_017::021b7104` copies request bytes `+0xc`/`+0xd` to `+0x24`/`+0x25`, and
   `ov_017::021b6e70` sets `+0xc` when the contacted roamer's `+0x17d` has bit 1 (`0x02`) and
   `+0xd` when it has bit 2 (`0x04`); on a grotto map (`func_0201b5d8`) it also sets `+0xc`/
   `+0xd` for `TreasureMapMetadata::GetMapType` 1 / 2. The only spawner that sets bits 1–2 of a
   roamer's `+0x17d` is `ov_017::021b5648`'s fixed-point grotto spawn: `DetailedTreasureMapData+1`
   = 1 (normal grotto boss) → `0x02`, = 2 (`LegacyBossMapData`, its alternate id) → `0x04`. In
   the `ov_023` results those two bytes select grotto-boss / legacy-boss handling (grotto byte 3,
   map drops, level).

So "an escape empties the battle party list" is **refuted**: nothing in the flight path touches
the party order list or the battle mask, and `02163c80` never asks about escape. A won fight
gives 0 (members alive in the party order) and a **normal four-member flight also gives 0** for
the same reason; the capture's fled fight reset the roamer exactly like a win (§ (d3)). A wiped
party gives 0 as well (no living member stands outside the battle, so `bVar8` stays true). In
single player the mask covers every active member: `ov_017::021b7284` builds the presence array
from every party order entry and `ov_017::021b848c` sets a bit for each (`Chara_Get` non-null);
scripted `0x78` battles take the same path. Apart from the battle start, bits are set only by the
guest join (`ov_000::02166e5c`, bit 1) and the session join (`ov_026::021dce34`), and cleared
only by the session leave path (`ov_017::02195658` → `ov_026::021dbd1c`); subset masks come only
from the session sync handlers (`ov_017::021cbcc0`, `ov_017::021c616c`). The `02163c80` = 1 branch
is therefore bounded to a **session (multiplayer) battle whose mask omits a living party member**
with the grotto/legacy-boss request flags: `ov_023::021f4c04` calls it with argument 1 from
`ov_000` state 10, which `ov_026::021d8ba0` sets only when `func_0202b7d8` says a session is
active. In single player it is unreachable. Then:

| outcome | the object | the recent list |
|---|---|---|
| won, a wiped party, or a single-player fled party (`02163c80` = 0) | `func_02076a8c` (every field reset, state byte to 1) then `Object3D::MakeHidden`: the monster **leaves the field at once**; reset signature flags `0x23`, monster -1, state 1, id 0 | never written in single player (`Zone3D+0x100d` = 0, § "The four-id recent list"); `02197324` is a no-op |
| `02163c80` = 1 (session subset battle with the boss flags; unobserved) | `ov_000::021688dc` leaves the object untouched: it stands where it stood, in state 9 (`FOUGHT`), which the encounter check skips and which the 25-unit release also skips (`ov_017::021a1ad0` excludes 8 and 9). `ov_023::021f4c04` (argument 1, the session defeat path) instead restores state 1 (`func_02076ccc(roamer, 1)`), clears `+0x17d` bit 7 (`0x80`) and posts field message `0x57` (`ov_017::021c9b20`) with flag 1, where flag 0 calls `ov_017::021a23b0` (reset + hide) | the id is removed (`02197324`) |

**Measured** (`build/oracle/field-F02/run/w.tsv` `ff9c9ceb1c75`, `run/w.jsonl`): each of the 19
contacts logs its own touch `T` (`1→8` 15 times, `2→8` 3, `10→8` 1), and the `after_contact` poll
420 frames (7 s) later finds the contacted roamer **in the same slot, same monster, state 9** in
all 19. The log never shows the battle's exit: the run restores an earlier RAM snapshot right
after that poll, so its later timeline is a replay of frames from before the fight. No `T` pair
of the whole log involves state 11 or 12 (only 0/1/2/3/6/7/8/10 exist), so the original does not
fade a defeated roamer through 11 or stand it in 12. The reset **frees** the object —
`func_02076a8c` → `func_02032e58` → `Object3D::Initialize` writes `+2` = `0xffff`, the spawner's
free test, and every group-0 row at the field entry of `f02-enter-ram.bin` carries the post-reset
signature (flags `0x23`, monster −1, state 1, id 0) — so the model's slot release is the same
state, not an abstraction. The **battle exits themselves are captured in `encounter-oracle-exit`**
(§ (d3)): a won fight and a fled fight both reset and hide the roamer at the exit, and the field
returns with no live roamer; the `02163c80` = 1 branch is bounded to a session subset battle with
the grotto/legacy-boss flags (§ (d2)), not to a flight.

The state-11 handlers, for the record: enter (`0x0207853c`) stops the object, fades it over
125 ms (`TransitionInheritedAlpha(obj, 0, 0x7d)`), plays effect `+0x178` and, with a battle
running, posts field message `0x87` (`ov_017::021c95ec`) with the map, the slot, the monster number
and `0xb`; update (`0x02078660`) resets and hides it at alpha 0. State 12: enter (`0x02078cc0`)
needs the party member at `+0x166` (false without it), faces it, `func_02032fd0(obj, 0xcc,
0xaf0)`; update (`0x02078d84`) waits `> 3000` ms (`0x02078e6c` = 3000) then wanders by type
(0 → stand, 2 → blink, else walk).

## (d3) Battle exit captures (encounter-oracle-exit)

Command (demo.sav, melonDS DS core 1.4.0 through `scripts/melondsds_host.py`; ~22 s):

```powershell
powershell -ExecutionPolicy Bypass -File scripts/melonds-battle.ps1 -Out build/evidence/encounter-escape-rule/oracle-exit
```

It repeats the recipe of `melonds-field.ps1` (demo.sav → `C01M09` → `C01` → `F02`) and replays
with `-Seed 4` the patrol to the first contact: frame 1220, slot 6, she-slime (monster 2, id 10),
zone 2, state 8, at (-61.045, 1.201, -40.398)
(`build/evidence/encounter-escape-rule/oracle-exit/contact-ram.bin` `49d4aca23bd6`,
`contact.json` `60eb74b3b967`). The 12 roamer objects are parsed at `GameState+8` entries
`0x70..0x7b`, the party at `GameState+0x474`; the offsets are those of
`crates/dq9re/src/roamers.rs` and `crates/dq9-formats/src/melonds.rs`. The parsed 02163c80 inputs
are in `build/evidence/encounter-escape-rule/capture-fields.txt` `56d6aea4c649`: the contact
request (the field battle task `GameResources+0x3718`, request at `+0x1c`) has `+0x24` = `+0x25`
= 0, kind 1, battle id 10, battle type -1 and mask `+0x34` still 0; the session word is 0
(`func_0202b7d8` = 0, single player), `Zone3D+0x100d` = 0, the party order is `[0, 3, 2, 1]`
(count 4), and all four party field objects (flags `0x0bc3`/`0x19c3`, i.e. `0x800` + `0x100` +
`0x80` + their type bit) have status word 0 (alive) and 481/681/557/327 HP before and after both
exits.

At the battle's first command menu (1000 frames from the contact, 60 Hz):
- the fought roamer is slot 6, monster 2, id 10, **state 9** at its contact position
  (`won-before.json` `b091c2ca0cbf`, `fled-before.json` `dfe7576eff35`);
- the party's four field objects are at the battle arena ((2.25, 0.05, 2.5)) while the map id
  is still 20002, and the other five roamers (slots 1–5, states 1/2) are reset: the state-9
  roamer is the only live one (the despawn test `ov_017::021a1ad0`, which skips states 8 and 9,
  clears them once the party field objects move to the arena);
- the recent-list ring at `GameResources+0x44b8` is `{0, 0, 0, 0}`, cursor 0
  (`GameResources` = 36,334,632 = `0x22a6c28`, from the pointer at `0x021d82e4`), and
  `Zone3D+0x100d` is 0, so field message 61 is not posted in single player (§ (d)).

| capture | what was done | exit | field state after the fade | files (sha256 first 12) |
|---|---|---|---|---|
| won | 1000 frames to the menu, then A every 24 frames (Fight/Attack) until the she-slime is defeated; A also closes the victory message | slot 6 reset at +1296 frames: flags `0x23`, monster -1, state 1, id 0 | map 20002, hero back at (-60.905, 1.196, -39.814), no live roamer (the field is empty until new spawns), hero moved on `Down`; party HP unchanged, gold 38,754 → 38,776 | `won.json` `2dc678f7f32c`, `won-field-ram.bin` `9bfa20d0a1b2`, `won-field.png` `f2b1a23b2307`, `won-menu.png` `ba105035468b` |
| fled | `Down, Down, A` selects Flee on the hero menu; all four panels show Flee, "Adenine flees." | slot 6 reset at +1079 frames, same reset signature, before the field returns | same map, hero and empty field; controllable (`Down` moved the hero from z -163078 to -155190); party HP and gold 38,754 unchanged | `fled.json` `4c4a369211cf`, `fled-field-ram.bin` `e10475ad5575`, `fled-field.png` `5bb323285614`, `fled-menu.png` `c60816a2bc54`, `fled-action.png` `7b733848045c` |
| loss probe | 1000 frames to the menu, then Defend for all four members for one round (`A, Down, Down, A`, then `Down, Down, A` for each companion) | none: the she-slime's round is Flee ("The she-slime flees.", `loss-probe.png` `f6401680ff30`) | all HP unchanged: 481/327/557/681 before and after (`loss-probe.json` `ce04c7aa02a8`, `loss-probe-ram.bin` `aaad462c9ef7`) | not captured (unreachable from this field state) |

Frame numbers in the table are relative to the restored contact core state. The contact's own
RAM image differs between runs in 13 transient bytes (heap and counters), not in any parsed
field, party or roamer field.

**What the exits prove.** In the original, both a won fight and a single-player party escape
reset and hide the roamer at the exit (`ov_000::021688dc` → `func_02076a8c` + `MakeHidden`, with
`02163c80` = 0). The fled capture is in the reset branch: the party escaped (Flee selected,
"Adenine flees.", field returns) and the roamer was still reset with the same signature as the
won fight. Three independent 02163c80 inputs checked in the captured RAM (`capture-fields.txt`
`56d6aea4c649`) agree: single-player session word 0 (`func_0202b7d8` = 0), the request's `+0x24`
and `+0x25` are 0 (the F02 she-slime is an ordinary roamer, not a grotto boss), and the party
order is still `[0, 3, 2, 1]` with all four members alive after both exits (so the "no living
member in the active party order" test is false for the win/flight and the "living member outside
the battle mask" test is never true, since the single-player mask includes all four). No flight
path writes the party order; `02163c80` never tests escape (§ (d2)).

**Port mismatch (app source out of this batch's scope).**
`crates/dq9-app/src/app/roaming.rs::settle` passes `leaves = !matches!(result, Some(BattleResult::Fled))`
and `Roamers::settle` enters state 9 (`FOUGHT`) for a flight; a win and a loss release the slot.
The original releases the slot for the fled fight too (a single-player 02163c80 is always 0), so
the app's fled cell should pass `leaves = true` like a win/loss; `crates/dq9-app/src/app/roaming.rs`
is outside this batch's owns block and is left for its owner. `fled.json` records
`matches_port: false` against the old port expectation (the script compares a fled fight with
"keeps the roamer in state 9"); `Roamers::settle` itself still models the 02163c80 branch
(`leaves` = 0) for the session path.

**Loss bound.** The demo party is four members at level 91/78/81/81 with 481+327+557+681 =
2,046 HP (maxima 693+676+717+717 = 2,803); `demo.sav` is in `C01M09` at 19.2.1 and F02's roamer
zones hold level 6–12 monsters. All four members Defending for one round left every HP unchanged
and the monster's round was Flee; no field action lowers party HP, and F02's doors (C01, F63,
S01M01, F38) give no way to a stronger zone from this state (`F44`'s zone 282, level 29–66, is
not one of F02's doors). A party wipe is therefore not reached; it remains the code's reading
and needs a weakened party or a stronger map.

## (e) The company (`ov_017::021b7284`, `0x0209afe4`)

1. The zone: (a)'s battle pick; its `Surroundings` mask from the ground stage.
2. A **scripted company**: the roamer's record in its own zone's `encbtl` list has a second value
   (13 records: `0x198b`… = chance 25 / 50 / 75 %, `eventbattle.bin` number 139–143); the draw `rand_below(100)`
   is taken whenever the monster is found (`func_ov017_021b8a34`); a hit uses that preset (not read here: `Surroundings::event_company`).
3. Otherwise the draw on the **world generator** (`NextRandomMax`): the touched monster's count `least + next(most − least + 1)`
   with the roamer word's bits 12–14 / 15–17 (**not** a weight and least as the wiki had it), then the number
   of kinds from bits 18–20 / 21–23 / 24–26 (weights for one, two, three kinds: `r = next(w1+w2+w3)+1`),
   then for each other kind a company word of the battle zone by weight (bits 12–14) and a count
   `least + next(most − least + 1)` (bits 15–17 / 18–20), then the shrink: while the total exceeds the party limit
   (zone bits 10–12) subtract `max(excess / 3, 1)` from each count in turn (the first stays ≥ 1), then the order
   (two kinds: a coin; three kinds: one of the six permutations of `0x020e8e3c`). Monsters 38–40, or a roamer with no record, come alone (count 1).

## (f) The stage (`func_0204bd7c`, `func_02033fa0`)

The record under the leader (`Character+0x114`, the ground ray's triangle: high seven bits of its attribute word) names the stage
`30000 + 100a + 10b + c` from its first halfword's three five-bit digits. `ov_000::02166880` puts **30116** in its place when
the map list has no such map or the code is 30000. **Checked on the ROM** (`encounter_rom.rs`): `F01`'s floor records read 30116
(714 triangles) and 30117 (112). Which of several stacked floors the game keeps is **[hypothesis]** (the highest).

## (g) The others in the fight

The geometry is known (`ov_000::021643d4`, `0x02164600`–`0x02164710`): each other monster of the battle is moved along the line to the
touched one until it is `(r₁ + r₂)/2 + 0x1000` from it, ground-clamped, and turned to face it; the party's field places are
kept and restored. **[unknown]** how the list of "others" is built: the encounter check stops at the first roamer
touched, and the list read at `+0xf78` of the battle context is not filled by any code reached; `Contact::others` is empty.

## Corrections to the wiki's `Encounters.md`

- a roamer's `encbtl` word: bits 12–14 / 15–17 are the **least and most** of the touched monster, 18–26 the kinds' weights;
  the "second value" holds a scripted-company chance and number;
- value 4 of `fld_mondata` is a size, not a speed; value 1/2 are bytes;
- the 49.48° is 126° (`0.7 π`);
- zone word bits 10–12 (party limit), 13–20 (region mask), 21–24 (wait) are **read**; bits 3–7 and 8–9 are not read by any code found.

## Not modelled / open

- **Oracle**: done on `F02` (night, morning, day, evening; "Claims checked") and, by the
  challenger, on `F38` (map 20038) over four phases; the won and fled battle exits are captured
  from the demo save (§ (d3)). Not done: a party wipe (bound in § (d3): the demo party's 2,046
  HP cannot be lost to F02's level 6–12 monsters), `F44` (its zone 282 holds monsters of level
  29–66) and every map met by a party other than level 91, so states 4, 5, 11, 12, the chase and
  dash speeds and the losing side of the notice decision never occurred; the surprise roll and
  the facing threshold; the company; the others in the fight.
- **The recent list is never seen populated**: the single-player capture reads
  `GameResources+0x44b8` as `{0, 0, 0, 0}` with cursor 0 because `Zone3D+0x100d` is 0 and the
  message-61 post is gated on `1 <` that byte (§ (d), (d3)); the ring's eviction (the fifth id
  overwriting the first), its clearance at a map change and its removal at a battle's end remain
  the code's rules of the multiplayer path, tested on the model only.
- **The fled fight** is captured (§ (d3)): the original resets and hides the roamer at the exit
  like a win. The rule of `ov_000::02163c80` is established in § (d2), not a hypothesis: it is
  the wipe/outside-battle-mask/boss-flags test, and its 1 branch is bounded to a **session
  (multiplayer) subset battle** with the grotto/legacy-boss request flags; in single player it
  is unreachable. The branch itself (object kept, state 9 from `ov_000::021688dc`; state 1 for
  `ov_023::021f4c04`) stays unobserved. The app's fled mapping still disagrees (it passes
  `leaves = false` for `Fled`; `crates/dq9-app/src/app/roaming.rs` is outside this batch).
- **The party members' `+0x1b2`** (the battle id a field character is bound to, written by the
  message-61 handler and cleared at the battle's end) is not modelled: the port has no field
  character to bind, and nothing it renders depends on it. In single player the gate skips the
  message-61 handler in the capture, so this binding was not exercised either.
- **Scripted battles** reach the same gated message-61 path; in single player the ring stays
  empty, so the port's scripted-battle id insert is unexercised and would only matter with a
  roamer id in the `0x8005` range.
- The leader's node (`+0xb8`): the model recomputes the nearest node each update; the game's own
  value equals it on 89–91 % of the spawns (228/257 author's; 179/202, 208/222, 353/388, 91/100,
  53/56 challenger's), so **the game keeps it differently** (**[unknown]** how: it changes while
  walking, not at each update). The spawn is reproduced with **the game's node**: on every spawn of
  both runs (see "Claims checked", (b)).
- **A standing party spawns** (272 spawns with no input at all over one challenger run, the longest
  after 67 s), so there is no rule against standing still. What the data shows is **the first step
  after a map is entered**: on a fresh `F02` arrival nothing spawned for 40 s of standing, and the
  first spawn came 2 frames after the first position change, although the slot's timer was already
  past 40 s. Cause **[unknown]**: the party block (`func_02073dfc`) does not vary with the
  standing time, and the `(byte)param_1[0xd] > 4` clause is a decompiler artifact, not a rule —
  `param_1[0xd]` is the low byte of the upper half of the graph pointer (`param_1 + 0xc` is the
  graph at `+0x18`), i.e. bits 16–23 of an ARM9 RAM address, `2`, so the clause never refuses.
  The model waits for the party's first step (`Roamers::stepped`) and has no other standing
  rule. The spawn tick also runs per party member (the tick's own `GetPartyMemberByIndex` loop
  with the roamer count around each), a multiplayer shape single player reduces to the leader.
- Roamer movement after the state is entered is `Character_Update` with the roamer's constants; whether a roamer slows when turning like
  the hero, the wall test of `0x020322c0`, and the alpha steps of a fade are **[hypothesis]**. The story-flag range of `0x02073d54`, A-button contacts (`+0xbe == 2` objects), multiplayer, solid monsters (`+0x17d & 6`: the fixed-point grotto/legacy-boss spawners of § (d2), whose request flags feed `02163c80`) are not modelled.
- `func_02028638` (the nearest node used when a roamer stops running) is approximated by the nearest node.
- **The notice marker [not modelled]**: during the first 226 ms of state 10, the update the table
  `0x020e893c` names for it (`0x020789a8`) sets the roamer's `+0x17a` to 1 and `+0x170` to the
  height of its head (`+0x48` plus its height × scale) plus a bounce (`+0x174`, which gains
  `3 × (0x70 − 2 × state_ms)` per update and never goes below 0), and clears `+0x17a` after
  226 ms, when the decision runs. While `+0x17a` is not 0, the roamer's draw (`0x02076bfc`,
  `ov_017::021a1d98` calls it) draws a **2D sprite facing the camera** there, after the model:
  `RenderConfig::SetObjectPosition((+0x44, +0x170, +0x4c))`, the camera's inverse-view rotation
  (`Camera+0x144`, `0x0202ed84`) as the object's rotation, then
  `SPRSprite::DrawTextureScaleRotateTranslate(+0x16c, 0, 1)`: texture 0 of the sprite sheet shared
  at `field context + 0x31f0` (`func_02076cc4` stores it at the spawn, `ov_017::021a2128`). The
  port draws nothing there (`app/roaming.rs` sets the model only). Not read **[unknown]**: which
  sheet `+0x31f0` holds and what texture 0 shows; **[hypothesis]**: the mark over a monster that
  has seen the party (the state, its 226 ms and the bounce fit). This is the one camera-facing
  thing a roamer draws; its model is not turned (see "Application wiring", Orientation).

## Symbols

The names this note establishes are in `re/symbols.txt`, section "Roaming monsters and
encounters" (`0x02032380 RandBelow` in the battle section).

## Claims checked

For a **third** reviewer who has not read the reasoning. **Subject**: the roaming-monster rules
above, on `F02` (map 20002, Western Stornway Region) and `F38` (map 20038), from `demo.sav` (party
level 91, so the monsters met are weak: they flee, vanish or are touched; none chased). **Method**:
the original runs in the melonDS DS libretro core, keys are pressed frame by frame (no write to its
memory); the twelve roamer objects of the map slot are read every frame (`melonds-state.md` §
"Field states"; reader `crates/dq9re/src/roamers.rs`). The logs have one numeric line per event: `S`
spawn, `T` state change, `C` contact (columns in the comments of `tests/encounter_rom.rs`), and —
in the challenger's runs — `frames.tsv` (the slot's timer each frame, hence the update's `dt`) and
`near.tsv` (every roamer within 3.0 on x and z, with its state). The model is the code in
`crates/dq9-core/src/encounter*` (`spawn_candidates` and `plan_spawn` are the spawn's node list and
point, `touches` the contact test — the functions the game's tick and the tests both read).

**Two independent runs.** The author's: `F02`, `-Seed 4`, random walk (idle 0.15), 60 000 frames
from clock 45.9 s, four phases: 257 spawns, 1197 state changes, 19 contacts. The challenger's:
`F02` seeds 17, 5 and 11 (202, 222 and 100 spawns), `F38` seeds 77 and 31 (388 and 52, the second
abandoned at a game freeze) and two patrols (56 and 22), with its own watcher (same keys, superset
of the logs). Its report, scripts and logs are in `build/evidence/j4-roaming-challenge/`
(git-ignored, local) — every verdict below was re-read on those logs while writing this section.

**Reproduce everything** (needs the ROM, `tools/build/melondsds_libretro.dll`, `build/sav/demo.sav`
and a release `dq9re`; ~3 minutes; the run is deterministic: two runs gave byte-identical logs, and
main RAM images that differ in two bytes at `0x023ffded`):

```powershell
cargo build --release -p dq9re
powershell -ExecutionPolicy Bypass -File scripts/melonds-field.ps1 -Out build/field
$env:DQ9_FIELD_DIR = (Resolve-Path build/field/run).Path; $env:DQ9_FIELD_REPORT = 1
cargo test -p dq9-core --test encounter_rom -- --nocapture
```

Evidence kept under `build/evidence/j4-roaming-oracle/` (sha256, first 12): `w.tsv` `ff9c9ceb1c75`
(the log), `recipe.txt` `543bc7cc8491` and `recipe.log` `3c97bbdb1aa3` (the route to `F02`),
`states-index.json` `1e525e98c84a` (20 states: ten RAM images and their core states, all map 20002),
`roamers-<state>.txt` (e.g. `roamers-c250.txt` `712a169c220a`), `battles.png` `13c77bfd3a23` (the first
screen of each of the 19 fights), `field-test.log` `020ca8789633` (the tests' output). Run length: 60 000
frames from the day clock 45.9 s (night), through 180 s (morning), 210 s (day), 390 s (evening) and
420 s (night again). The challenger's, same base (sha256, first 12): `report.md` (the verdicts),
`runA-F02-seed17/run/w.tsv` `b77d83ff033b`, `runC-F02-seed5-wait/w.tsv` `d6c52ae20f11`,
`runF-F02-seed11-ticks/w.tsv` `201f6dbd0084` (and its `near.tsv`/`frames.tsv`), `runB2-F38-seed77/w.tsv`
`3be6a3f35b06`, `runD-F38-patrol-east/w.tsv` `b0d920ca0bd8`, `runE-F38-patrol-ticks/ticks.tsv`
`1ed7b0919192`, `runG-F02-stand-push/frames.tsv` `c080b29a277b`, and its analyses `analysis-all.log`
`0b8d59bebce8`, `analysis-box-metric.log` `0f89b71312ed`.

The tests read `F02`'s map and graph, so the challenger's `F38` runs were read with a copy of the
test pointed at `F38P00.bin` and map 20038 (not in the repository); only its numbers are cited
here. The four runs the repository's test reads are the author's and the challenger's A, C and F:

```powershell
$env:DQ9_FIELD_DIR = '<build/oracle/field-F02/run | …/runA-F02-seed17/run | …/runC-F02-seed5-wait | …/runF-F02-seed11-ticks>'
cargo test -p dq9-core --test encounter_rom
```
All four give 11 passed; this batch's logs are `build/evidence/j4-roaming-fix/test-<run>.log`.

| Claim | Verdict | Evidence |
|---|---|---|
| (a) the zone is drawn per spawn from the hour and the node mask | **confirmed**, two maps, two branches untested | 0 violations over ≈1,250 spawns: author 257 (night → zones 2 and 3, kind 1 and 2; phases 1–3 → zones 0 and 3, kind 0 and 2), A 202, C 222, F 100 (`F02`: night on 81–89 mask-1 nodes all to zone 2, never a kind-0 zone at night nor a kind-1 one by day), B2 388, D 56, E 22 (`F38`: zones 36 kind 2 mask 3 and 37 kind 2 mask 4 — zone 37 only on mask-4 nodes and never zone 36 on one; the zone-37 `(7−4)×1000` wait respected). The monster is always in the drawn zone's list and the zone id is the object's `+0x168`. Not exercised: every spawn had a zone meeting the node's mask, so the "none → any eligible zone" fallback never ran; `F38`'s zones are all kind 2, so the hour rule was only discriminating on `F02`; the zone's monster weights and the draws' distribution were not tested (membership only) |
| (b) spawn tick, node, point, count limit | node and point **confirmed given the game's node `+0xb8`**; tick **weaker** | The node is among `spawn_candidates` and the point equals the model's (the node, or the point brought onto the path) to 2 `fx32` on **every** spawn when the game's own node is replayed as the draw: 257/257, 202/202, 222/222, 100/100, 388/388, 56/56, 22/22; the most-ahead candidate is taken whenever one is ahead (201/201, 143/143, 143/143, 253/253, 31/31) and no spawn went behind the party while one was ahead; the leader's own node is taken only above 5.0 in **3-D** (11 spawns over the runs have x-z ≤ 5.0 and 3-D > 5.0, none the reverse); 0 spawns within 3.5 of the leader, 0 in another roamer's box, 0 with three roamers in the leader's box. Tick: spawns only at slot-timer updates whose timer reached a second (min reading 990 with `dt` 33 = 1023, none below), but the step is 33 **or 50 ms** and the threshold is only bounded to (990, 1023]; and the model's conditions are **necessary, not sufficient**: on `F38` run E 39 updates allowed a spawn and 17 did not — one episode of 17 ticks (leader at y −0.89 on node 11, its own node the only candidate, two roamers near) where the game did not spawn; the unmodelled clauses are the probable cause. The earlier "2 of 257 [unknown]" and its 2 % tolerance were a flaw of the test's draw 0, not a game behaviour: the game's node reproduces all of them |
| (c) roamer states | **confirmed** for 0, 1, 2, 3, 6, 7, 10 with each update's own `dt`; **[hypothesis]** for 4, 5, 11, 12 (never seen) | 0→1 only at an update with reading + `dt` ≥ 1001 (author 252 changes, readings 974–990); 1→2/3 only with reading + `dt` ≥ 4001 (author, A, B2, C, D: 0 violations — the literal 3960 ms readings of B2 and C were 50 ms updates, 3960 + 50 = 4010); 3→1 after 462 ms (every one of 56); 10→6/7 at reading 198 (every one); the post-update values are 1007–1023 and 4010–4059, so the thresholds are only bounded to **(990, 1007]** and **(3993, 4010]**: consistent with 1001/4001, **not pinned** to them. "6→1 after 1386–1452 ms" holds **only for the author's run** (17/17): the challenger measured A 18/20, C 29/32, B2 90/113, D 12/17, the others shorter (792, 957, 990 and 0 ms): a flee ends when its 10.0 run is done **or on a wall**, not at a fixed time (the model ends it on the distance; test `a_flee_ends_on_its_run_not_on_a_fixed_time`) |
| (d) contact | **confirmed**, radial, necessary and sufficient at one update | ≈100 contacts (A 23, C 15, F 12, B2 30, D 40 of 13 distinct after the replays, E a subset): the leader is inside the model's `touches` (the roamer's `touch_reach` plus half the leader's, on x, on z and in distance) at the frame the roamer entered state 8 — 0 outside, with no slack (`logged_contacts_are_within_the_models_reach`). The converse, from `near.tsv`: no roamer of state other than 0, 8 or 9 stays in that reach more than one update (2 frames) without a touch — 0 episodes in D, B2, F; 1 in C, a roamer already in state 9 (the one fought, outside the claim); the touch follows the first in-reach row by exactly 2 frames. The box test (|dx|, |dz| ≤ reach) is **not** sufficient: 7 in-reach untouched episodes of 65 in D, 12/236 in B2, 3/94 in C, 1/41 in F. The author's log has no `near.tsv`, so only the first half runs on it. **[hypothesis]** for the 126° facing threshold and the surprise roll: of the author's 19 first battle screens, 6 show a party-first message ("doesn't notice the party's presence", "is too stunned to move") and none a monsters-first one; the other screens had not shown theirs |
| (d2) the recent list and the battle's end | **confirmed** state 9 through the battle and **captured** the exits: a won fight and a single-player fled fight both reset/hide the roamer; the single-player recent ring stays empty; **02163c80 rule established** (wipe + living member outside the battle mask + grotto/legacy-boss request +0x24/+0x25); the 1 branch is bounded to a session subset battle and is unreachable single-player; the port's Fled cell is contradicted | `build/evidence/encounter-escape-rule/`: `capture-fields.txt` `56d6aea4c649` (contact request +0x24/+0x25 = 0, mask 0, session word 0, party order `[0,3,2,1]` count 4, four members alive after both exits), `oracle-exit/contact.json` `60eb74b3b967`, `contact-ram.bin` `49d4aca23bd6`, `won.json` `2dc678f7f32c` (reset, matches port), `fled.json` `4c4a369211cf` (reset, `matches_port: false` against the old port mapping), `won-field-ram.bin` `9bfa20d0a1b2` and `fled-field-ram.bin` `e10475ad5575` (map 20002, empty field, hero controllable), `won-before.json` `b091c2ca0cbf` and `fled-before.json` `dfe7576eff35` (state 9, recent ring `{0,0,0,0}`, `Zone3D+0x100d` 0), `loss-probe.json` `ce04c7aa02a8` (F02 monsters flee, HP unchanged) |
| (e) company | **[hypothesis]** | all 19 fights of the author's run show one monster (`battles.png`); the challenger's fights likewise; the model's draw for these roamers was not compared |
| (f) stage | **[hypothesis]** | not checked on `F02` or `F38` (the screens show the field backdrop) |
| (g) others in the fight | **[unknown]** | no fight had a second monster, so there was nothing to pull in |

**What was not tested.** `F44` (monsters of level 29–66 in its zone 282) and any party weaker than
level 91: every contact was with a level 6–12 monster, so states 4, 5, 11 and 12, the chase and
dash speeds and the losing side of the notice decision were never observed. Not tested either: a
phase change exactly on a spawn tick; the fallback zone choice when no zone meets the node's mask;
the zone and monster weights and the `rand()` distribution; a party of more than one member and
multiplayer; the 126° facing threshold; the surprise roll; the company, the stage and the others
pulled into a fight; a party wipe (not reachable from the demo save, § (d3)); the cause of the
17-tick `F38` no-spawn episode and of the first-step effect after an arrival (only bracketed: it
ends with the first step); the exact threshold constants (1001/4001 against anything in
(990, 1007] and (3993, 4010]).

What would refute them: (a) a spawn at night from a kind-0 zone (or by day from kind 1) in a run
of `scripts/melonds-field.ps1`; (b) a spawn on a node that is neither linked to the leader's node
nor the leader's own, or that is behind the party while a node is ahead, or a point different from
the model's when the game's node is replayed as the draw; (c) a change out of state 0 at an update
with `state_ms + dt < 1001`, or out of state 1 with `state_ms + dt < 4001`, `dt` being the frame's
own (`frames.tsv`); (d) a contact with the leader outside `touches`, or a roamer of state other
than 0, 8 or 9 inside that reach and not touched after two frames. Try different seeds (`-Seed`),
and start `F38`/`F44` the same way (the recipe only needs a different door).

## Application wiring (j4-roaming-play)

`crates/dq9-app/src/app/roaming.rs` draws the roamers of the loaded map and hands their contact to
the existing battle entry (`App::start_encounter`). It is wiring, not a second model: the spawn tick,
movement, notice decision, contact, surprise roll, company and stage are `dq9_core::encounter`'s.

- **Lifecycle.** `enter_roaming` runs after every map load. A different map starts a fresh
  `Roamers` (timer, spawn count, graph and generators); a reload of the same map (time of day, a
  scene rebuild) keeps the `Roamers` and drops only the scene indices of the field models, because
  the new scene's instances are different objects. A new ROM, save or new game clears the cached
  ROM tables. The step runs only on the field's 30 Hz update, after the field task and before the
  animation; the field loop already skips it while a conversation, an event, a cast reload, a map
  change or a battle holds the field.
  `j4-battle-lifecycle` fixes the conversation guard: a regression freezes spawned monsters
  and generators while text is active and checks their update resumes after closure. This is
  the application's pause contract, not an original-engine timing oracle.
- **Models.** One field model is added per monster number of the map's `encfld` zones at load
  (`enemy/<code>_f.mon`, first `.cchr`), from that number's `mon_data` code, never another
  monster's archive. A spawn takes a free instance from that number's pool; the model is placed at
  the roamer's `position` and `angle` with scale `scale / 4096`, its motion follows the state
  (`stand`, `walk`, `run`, `appear`; a missing name falls back within the same archive), and its
  alpha is `GetInheritedAlpha`. A model added after the scene was uploaded forces one renderer
  rebuild; nothing else does.
- **Orientation (`j4-field-facing`).** The model is drawn at the roamer's own heading and **not
  turned to the camera**, as in the original: `ov_017::021a1d98` draws each visible roamer with
  `0x02076bfc` → `Character::Draw` → `Object3D::Draw`, whose `PopulateRenderConfigWorld`
  (`0x0203575c`) builds `RotY(+0x54)` unless flag `0x80000` of `+0x6c` (the camera's matrix) is
  set, and that flag is clear on all 50 live roamers of the ten original RAM images of
  `build/oracle/field-F02`; the camera angle (`0x0202e800`) is read by none of the state
  handlers, and the F-map camera does not rotate (`camera+0x70` = 0 in every state). The port's
  roamer at the position, heading and camera of six of those states shows the same side as the
  melonDS capture (`build/evidence/j4-field-facing/roamers-original-left-port-right.png`: a
  funghoul and a hammerhood at heading 235° and 221° are seen from behind in both). Detail and
  addresses in [`../app/rendering.md`](../app/rendering.md) § Field monsters. A model's own
  billboard commands (27 of 397 field bodies) are the only camera-facing parts. **Not modelled**:
  the field draw loop shows only the `7 − party members on the map` nearest visible roamers.
- **Generators.** One live stream is shared by the field and every battle. A map's `Roamers` are
  seeded from the application's `World` (so `--seed` reaches the spawns and companies); every field
  step copies the roamers' `CRand` and world generator into `World`, a battle starts from that state
  (contact or scripted), and `App::settle_roaming` copies the advanced state back through
  `Roamers::set_generators`. No pre-battle draw is replayed after a map change or a scripted battle.
- **Settlement.** A contact stores its slot. `Roamers::settle` follows `ov_000::021688dc` and
  `ov_017::021c8c44`: a won monster's slot is **released at once**
  (the original resets and hides its object at the battle's exit; no state 11 or 12 and no fade),
  and the application releases its field model on the next `sync`; the **capture proves the fled
  fight is released the same way** (§ (d3)). `Roamers::settle` keeps a `leaves = false` branch
  that models the 02163c80 = 1 path (object kept in state 9, `FOUGHT`, which the contact check and
  the 25-unit release both skip); that branch is the session subset battle with the boss flags
  (§ (d2)), unreachable in single player, so the app's `Fled → leaves = false` mapping is wrong
  (`crates/dq9-app/src/app/roaming.rs` is outside this batch's owns block and should pass
  `leaves = true` for all three outcomes). Both cases drop the battle's id from `+0x44b8`. The
  touch inserts it (the original's own writer is field message 61 at the battle's start, § (d)),
  so the same roamer is not touched again while its id is in the ring, and the ring ages by
  overwriting. The party, drops and story triggers are settled only by `settle_battle`, so a
  contact pays once. The field log's `after_contact` state 9 is the battle's start state; the
  exits themselves are the captures in § (d3).
- **Party numbers.** The notice decision and the surprise roll read the first living member's
  attack plus defence and the highest deftness among living members from
  `Character::fighter` with the cached `ItemStats` and `BattleParams`: level table and worn
  equipment both count. The level tables are applied at the first contact (or fight), so a new
  game's empty attributes are filled first.
- **Scripted companies.** `Surroundings::event_company` is the `eventbattle.bin` record the
  `encbtl` roamer word names (its preset bits); the tables are read once with the map tables, so a
  scripted company is no longer silently replaced by the drawn one.
- **Field models.** Every pooled field model's instance matrix is uploaded each frame, including a
  released model's zero matrix: a defeated, despawned or respawned roamer leaves no ghost on the
  renderer. The per-frame path allocates nothing for the twelve slots.
- **Headless.** A run without a window does not roam (its recorded traces keep replaying); the
  window and the Web always do. The native behaviour tests switch it on explicitly.
- **Not modelled** (unchanged from the core): the story-flag range of `0x02073d54`, A-button
  contacts, multiplayer and the solid grotto/legacy-boss roamers (`+0x17d & 6`, § (d2)). The party block passes the leader alone: only it is
  a field character in this model, so the other members have no position to hand over
  (`StepInput::party` is `[None; 3]`).
