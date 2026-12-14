# Starflight Express

Implementation: `crates/dq9-formats/src/starflight.rs` (overlay 17's conductor table),
`crates/dq9-core/src/starflight.rs` (trigger actions 215/216, the stop list and rides),
`crates/dq9-app/src/app/services/starflight.rs` (the list screen), the app's station hook
(`app.rs`/`map.rs`). Sources: the DQIX wiki *Starflight-Express* and the European ROM
(`YDQP01`), with EU overlay 17 and decompilation addresses (overlays 2 and 17 have the same
addresses on EU and USA).

## The conductors' task

`ov_017::021a8614` starts the task, `ov_017::021a86d0` runs it. It was entered two ways:

- trigger action **215** (`0xd7`, `Trig_RunAction` case `0x73` at `0x02061c14`), compiled by
  `Trig_CompileWords` (`0x0205ec80`, case `0x6b`): the action's argument is the mode (0
  Stella, 1 Sterling) and the two 32-bit operands hold four stop bytes, **high half first**
  (`operand 0 high, low; operand 1 high, low`), zero meaning no stop. `triggerS14.bin`
  carries **10** action-215 records, all in `room 6401` attached to conductor NPC 2 (Stella)
  or 203 (Sterling).
- talk service facility **11** (`<ARKSANDY>`, tag code 11 of `func_0206f550`'s table at
  `0x020f0afc`; `func_0206f6cc` case `0xb` calls `021a8614(field, 0, 1, 2, 3, 4)`): mode 0
  with stops 1–4. No string of the European record tables carries `<ARKSANDY>` (0 of 51,089
  strings dumped by `dq9re text --lang en`), so the tag path is not wired in the port.

Action **216** (`0xd8`, `Trig_RunAction` case `0x74`) writes global `+0x27b4`: the stop the
train is at. Condition **0x5f** reads that halfword. `triggerS14.bin` carries 6 action-216
records: two set 2 (after `ev25524` at 5.2 and `ev28800` at 10.8), two set 1 (after `ev14900`
at 14.6 + a branch variant), and two set 0 (after `ev29402` at 19.2 + a branch variant).

`triggerS14.bin`, room 6401, event 0 (talk), action 215's story ranges:

| range | NPC | mode | stops |
|---|---|---|---|
| 6.1..10.8 | 2 (Stella) | 0 | 1, 2 |
| 15.1..15.1 | 203 (Sterling) | 1 | 1, 2 |
| 15.3..16.2 (event 1) | 203 | 1 | 1, 2, 3, 4 |
| 17.1..17.1 / 17.1..17.2 | 203 | 1 | 1, 2, 4 (`0x00040000`) or 1, 2, 4, 5; event 1 also 1, 2, 3, 4 |

## Words (`data/bin/menu/str_ark.gp2`)

Member `str_ark_en.nat` (system-strings layout, `MessageTable`). The menu rows are strings 1
to 6:

| number | text |
|---|---|
| 1 | The Observatory |
| 2 | Alltrades Abbey |
| 3 | The Realm of the Almighty |
| 4 | Gittingham Palace |
| 5 | The Realm of the Almighty |
| 6 | Cancel |

Line 100 opens the list (Stella); Sterling's lines are the same numbers **+ 100**
(`func_ov017_021a933c`): 200..204. Same-stop question: 101/201 ("...Hang on, that's where we
are already..."), Yes 102/202, No 103/203.

## The destination table (overlay 17, `0x021a91e8`..`0x021a9248`)

Read from overlay 17's decompressed bytes at the overlay's load address (`0x0218b5a0` on the
European ROM); `dq9_formats::starflight::read` reads the 32-bit words:

- Stop maps and y/facing words at `0x021a91e8..0x021a920c`. The x and z of the stops' own
  places are immediates in `ov_017::021a86d0` state 99 (`0x021a8f..`): the table below is
  the whole `Save_Warp+0x10` position (`fx32`, 4096 = 1.0) and facing (`fx32` radians):

| stop | name | map | position (x, y, z) | facing |
|---|---|---|---|---|
| 1 | The Observatory | 4504 | (-13.0, 4.2, -13.0) | 0 |
| 2 | Alltrades Abbey | 20007 | (-43.0, 1.3, -34.0) | 0 |
| 3 | The Realm of the Almighty | 4301 | (0.0, -6.8, 0.0) | π (`0x3244`) |
| 4 | Gittingham Palace | 20034 | (4.0, 1.3, 65.0) | 0 |
| 5 | The Realm beyond | 4400 | (0.0, -5.8, 1.0) | π (`0x3244`) |

- Leaving scenes (`0x021a9210..0x021a9228`), chosen by the stop the train is at and the
  target:

| current stop | target | scene |
|---|---|---|
| 1 Observatory | any | 29506 |
| 2 Alltrades Abbey | 4 Gittingham | 29500 |
| 2 Alltrades Abbey | other | 29515 |
| 3 Realm of the Almighty | any | 29509 |
| 4 Gittingham Palace | 2 Alltrades | 29503 |
| 4 Gittingham Palace | other | 29516 |
| 5 Realm beyond | any | 29512 |

- Arriving scenes (`0x021a922c..0x021a923c`), by target: 29507 (stop 1), 29501 (stop 2),
  29510 (stop 3), 29504 (stop 4), 29513 (stop 5). The conductor task parks the arrival scene
  behind the leaving one (`ov_017::021bbbf8`, event context `+0x11c`); the leaving scripts
  call native 810 (`ov_001::02162210`: moves the parked scene into `+0x11a`, the native-538
  next-event slot) and query native 834 (`ov_001::02163164`: parked != 0).
- Two story scenes replace the arrival (`0x021a9240` = 28800, `0x021a9244` = 29210):
  - 28800 when story is **10.8.1**, mode 0 (Stella), target 1 (Observatory) and game-wide
    flags **4..=10** are all set (the end of each story thread).
  - 29210 when story is **17.1.1**, mode 1 (Sterling), target 3 (Realm of the Almighty) and
    flag **21** is set.

Same stop (`target == current`): state 5 asks line 101/201; Yes says 102/202 and changes map
to the stop's own place with **no scene** (and, for stops 2/4, calls
`ov_017::021a65c4`, not read); No says 103/203 and shows the list again.

## The scenes' maps and how the party arrives

From the event lists and `data/evspt_lv5/ev2950x.gp2`/`ev2951x.gp2`:

- 29515/29500/29503/29516 (the Alltrades/Gittingham leaving scenes) have event map 20207
  (`F07M02`, Newid Isle ending) or 20341 (`F34M01`, Gittish Empire ending); 29506/29507 are
  on 4504, 29509/29510 on 4301, 29512/29513 on 4400.
- The arrival scenes ending on the town maps leave the party on that map (4504/4301/4400).
  The two field-stop arrival scenes end with native 807 (`ov_001::02161f80`), which writes
  `Save_Warp`: 29501 sets map 20007 at (-42.93, 1.28, -34.69) entry 0; 29504 sets map 20034
  at (3.98, 1.26, 64.59) entry 0. The stop table above gives the rounded own-place points
  (-43, 1.3, -34) and (4, 1.3, 65), used by the same-stop warp and by the port's arrival.
- The special scenes 28800 (Observatory, all threads) and 29210 (Realm) are listed on event
  map 4499 (`X04M99`, All Events) by `eventlist_lv5.bin`; their continuation is not read.

[hypothesis] The stop-table point is the intended final standing point of a ride as well as
the same-stop warp: it lies within 1 unit of the arrival scenes' `Save_Warp`/event starts;
the cutscene's own actor movements end elsewhere and were not compared with a DS state.

### Returning to the train

Maps 4504 (`X05M04`), 4301 (`X03M01`) and 4400 (`X04`) have a type-2 doorway whose warp
destination is `S14M01` (map 6401):

- 4504 `.bmbl` record 12 (`0x74` class 0, number 8, flags 0x68 = 0x40|0x20|0x8):
  destination `S14M01`, arrival (0.57, 0.1, 2.25), orientation -2.374 rad;
- 4301 record 19 (class 0, number 3, flags 0x68): `S14M01`, (0.5, 0.1, 0.8), -2.356;
- 4400 record 47 (class 0, number 24, flags 0x68): `S14M01`, (0.5, 0.1, 0.8), -2.356.

`dq9re doors` finds no doorway or warp to `S14M01` in `F07M00` (20007) or `F34M00`
(20034); how the party reboards at the two field stops is **[unknown]** (the late-game
whistle, item 22256, is not read here).

## Port model

- `dq9_formats::starflight::read` reads the maps/y/facing/scene words from overlay 17;
  `dq9_core::starflight` parses action 215 (`station_call`: mode + high-first stop halves),
  action 216 (`stop_action`/`apply_stop_action`), reads/writes global `+0x27b4`
  (`Raw::Global27b4`), selects the leaving/arriving scene and enforces the story gates
  (`Gates::read`: flags 4..=10, flag 21). A stop not in the offered list is
  `Refusal::NotOffered`: no state or map changes.
- `talk_call` matches the map's trigger file at the conversation event with the current
  story track, returning the call only when the matched record is a pure action-215 list
  (`triggerS14`'s station records). `trigger/action.rs` does not dispatch 215/216 (outside
  this batch's scope), so the application reads the trigger chain from the ROM at the
  station talk and sets the global stop after a travel; event-1/event-11 action-215/216
  records are parsed and tested but not executed in the app yet.
- Arrival uses the stop place (map/position/facing above) for every ride. The leaving and
  arriving **scenes are selected and logged**; their cutscenes, natives 807/810/834 and the
  `ov_017::021a65c4` field transition are not played. The travel changes no save block and
  no flag except global `+0x27b4`.

## Tests

- `dq9-formats::starflight::tests`: the table decoder on a synthetic overlay; short overlay.
- `dq9-core::starflight::tests`: action 215 half order, action 216 stop global, refusals,
  same-stop/ride scene selection, special story scenes, Sterling's +100 lines.
- `crates/dq9-core/tests/starflight_rom.rs`: the real table and words, all 10 action-215 and
  6 action-216 records of `triggerS14.bin`, the scenes' existence/place maps, and the
  continuous round trip 6401 → 4504 (via 29515/29507) → station doorway back to 6401 → 20007
  (via 29506/29501) with a refused closed destination and unchanged flags.
- `dq9-app::app::services::tests`: the list rows/words, ride/same-stop pending travel, the
  station talk trigger opening the list (`the_station_talk_trigger_opens_the_list`), and a
  headless S14M01 map change to 4504 at the table's position.

## Evidence

Recorded under `build/evidence/j6-starflight/` (see the batch report for file hashes):
the `starflight_rom` test log, the full `verify.ps1 -RequireRom` log and `parity.ps1`.
