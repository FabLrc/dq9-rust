# Unknown and hypothesis index

Every `[unknown]` and `[hypothesis]` marker of the reverse-engineering notes in
`docs/re/`, one row each: the line, the marker, the note's own words and what would settle it.
This is a generated inventory, not a second source: the notes stay authoritative, and the
index never edits or moves a marker.

Command: `./scripts/unknowns.ps1` lists every occurrence as `file:line [marker]` and prints
the per-note and total counts; `./scripts/unknowns.ps1 -Check docs/re/unknowns.md` fails when
a row, a per-note count or the total drifts from the notes (a future guard). The index is the
one file of `docs/re/` the script does not scan for markers.

**Total: 371 markers in 31 notes.** (183 `[unknown]`, 188 `[hypothesis]`.)

## [battle-data.md](battle-data.md) — 6 markers

| Line | Marker | What the note says | What would settle it |
|---|---|---|---|
| [battle-data.md:42](battle-data.md) | `[unknown]` | …bit 15 set on 388 of 438 on this ROM (the wiki gives all 438 — what it marks is [unknown]) | ROM check: correlate bit 15 over all 438 records with a record property (e.g. boss flag) |
| [battle-data.md:97](battle-data.md) | `[unknown]` | [unknown]: the list's `+0x0E` and `+0x10`–`+0x1F`;… | ROM check over the 438 records for these fields' values, and decompile their readers |
| [battle-data.md:155](battle-data.md) | `[unknown]` | [unknown]: `+0x08` bits 10–13 and 27–28;… | ROM check over all records; decompile the readers of `+0x08` bits 10–13/27–28 and `+0x1C` bits 14–18 |
| [battle-data.md:411](battle-data.md) | `[unknown]` | [unknown]: how a map chooses among its zones;… | decompile the map's zone selection; ROM check over the `encfld`/`encbtl`/`fld_mondata` records |
| [battle-data.md:526](battle-data.md) | `[hypothesis]` | …restoring at the end of each motion is the same place ([hypothesis] for the moment). | a frame capture of two chained commands showing where the original restores positions |
| [battle-data.md:534](battle-data.md) | `[hypothesis]` | …`HOLD` (40 ticks) is still the [hypothesis] grouping of lines into windows, not a bound on a motion. | a capture comparing the original's window cadence (`67` reaction queue) with the 40-tick `HOLD` |

## [battle-text.md](battle-text.md) — 5 markers

| Line | Marker | What the note says | What would settle it |
|---|---|---|---|
| [battle-text.md:11](battle-text.md) | `[hypothesis]` | …Counts and addresses below were measured or read on this ROM; a value the wiki only inferred is marked [hypothesis]. | none: the line states the note's notation, not an open question |
| [battle-text.md:108](battle-text.md) | `[hypothesis]` | …the engine's condition handlers were not decompiled here, so the position is [hypothesis] — the values on the game's names agree with the text (the named men are 0, most monsters 2). | decompile the `IF_M_NAME`/`IF_I_NAME` condition handlers' bit test (the wiki marks it INFERRED) |
| [battle-text.md:160](battle-text.md) | `[unknown]` | - [unknown] the high halfword `0x39` of `actmsg`'s record 0, and the meaning of the four `str_bres` records that hold paths. | ROM check of `actmsg` record 0's high halfword and the four `str_bres` records; the reader's code |
| [battle-text.md:162](battle-text.md) | `[unknown]` | `str_bres` records that hold paths. - [unknown] grammar bits 26–31 (the wiki leaves them open). | a ROM check of every grammar record's bits 26–31, or the decompiled message parser |
| [battle-text.md:163](battle-text.md) | `[hypothesis]` | - [unknown] grammar bits 26–31 (the wiki leaves them open). - [hypothesis] the gender bits 24–25: the wiki's reading, not the condition handlers' code. | decompile the gender condition handler and check the names' bits against the wiki's reading |

## [battle-transition.md](battle-transition.md) — 7 markers

| Line | Marker | What the note says | What would settle it |
|---|---|---|---|
| [battle-transition.md:6](battle-transition.md) | `[hypothesis]` | …Everything below is observed on the original unless marked [hypothesis] / [unknown].… | none: the line states the note's notation, not an open question |
| [battle-transition.md:6](battle-transition.md) | `[unknown]` | …Everything below is observed on the original unless marked [hypothesis] / [unknown]. Frame numbers are emulator frames (60 Hz) from a core state saved on the frame a roamer touched the party (state… | none: the line states the note's notation, not an open question |
| [battle-transition.md:100](battle-transition.md) | `[hypothesis]` | …field step runs (screen mean unchanged for 12 frames) while the game loads `ov_000` and the battle's data: [hypothesis] a blocking load, not a designed delay \|… | a ROM trace of the 12-frame freeze showing the zone load blocking (`ov_017::021b790c` state 0) |
| [battle-transition.md:112](battle-transition.md) | `[hypothesis]` | …the screens fade to black over ~15 ticks (frames 1043-1057), stay black 95 frames (field reload, [hypothesis] load time), the bottom (3D) screen comes up over ~30 ticks (`BattleTask` state 5,… | instrument the original's field reload, or a parity test comparing reload time across maps |
| [battle-transition.md:157](battle-transition.md) | `[hypothesis]` | …shown and instant runs diverge past it on the roamers' draws, a [hypothesis] recorded before this batch. | a parity run reconciling the shown and instant routes' roamer draws |
| [battle-transition.md:171](battle-transition.md) | `[unknown]` | Not modelled / [unknown]: the intro camera's script (the arc above is measured, its source in `ov_000` not read), the map screen's own transition on the top screen, and whether the… | read `ov_000`'s battle-intro camera script (the arc's source) and the top screen's map transition |
| [battle-transition.md:174](battle-transition.md) | `[hypothesis]` | …is the blocking zone load rather than a designed delay (`ov_017::021b790c` state 0's `func_02015438` loop, [hypothesis]). | a trace of `func_02015438`'s loop during the freeze |

## [battle.md](battle.md) — 47 markers

| Line | Marker | What the note says | What would settle it |
|---|---|---|---|
| [battle.md:24](battle.md) | `[hypothesis]` | …No license: facts only, never copied, and [hypothesis] here until re-checked on our ROM or in the cited function (`external-resources.md`). | none: the line states the note's notation, not an open question |
| [battle.md:95](battle.md) | `[hypothesis]` | …is the one at `0x02108ddc` seeded at `0x0200f540` is the wiki's USA reading, not checked on EU ([hypothesis]); `func_02089630` on EU does call `GetBTRandom` (`0x020741e0`) | read EU `0x0200f540`/`0x02108ddc`'s generator |
| [battle.md:113](battle.md) | `[hypothesis]` | …the result is both current and maximum HP. `init_monster_hp(world, table_hp, set_battle)`. [hypothesis]: the third argument is "a scripted battle" (the wiki reads the setup's `+0x0C` ≠ −1);… | read the setup's `+0x0C` and `InitMonsterBattleStatus`'s callers |
| [battle.md:157](battle.md) | `[hypothesis]` | …party without a scaling number: one draw between the least and the most, then the spread's (2 draws). [hypothesis]: where the truncations fall for the 2-draw arm.… | an oracle case with a party heal in the 2-draw arm |
| [battle.md:442](battle.md) | `[unknown]` | …bits the port does not carry (bit 0, `0x10`, `0x80000`, bit 3), so only the die and the cap are modelled ([unknown] what they would change on a chapter-2 state).… | a chapter-2 state with those status bits set (bit 0, `0x10`, `0x80000`, bit 3) |
| [battle.md:692](battle.md) | `[unknown]` | …What they are is not established ([unknown]; the wiki lists four actions that draw before any target, which is not this). | a battle capture of the targeting draws (`func_ov000_0215440c`/`021540fc`) |
| [battle.md:715](battle.md) | `[hypothesis]` | …Which is right in play is [hypothesis] (the oracle may be right if Woosh's 0.75 is not the resistance but a separate integer step in a damage handler;… | a state of the original at a Woosh critical |
| [battle.md:733](battle.md) | `[hypothesis]` | …on the world's generator, one draw per monster in the order they stand (group by group: [hypothesis] for the order), table HP for a set battle (no draw);… | a capture or RAM trace of the world generator's HP draws at setup |
| [battle.md:754](battle.md) | `[hypothesis]` | …`fld_mondata`'s "run margin" is not read by the battle's flight (below): it belongs to the field ([hypothesis]). | read the field's use of `fld_mondata`'s run margin |
| [battle.md:767](battle.md) | `[hypothesis]` | …Sorted highest first by `func_020749ac` (a non-stable quicksort): [hypothesis] that ties break by order. | read `func_020749ac`'s comparison |
| [battle.md:773](battle.md) | `[hypothesis]` | …A party member's command is the player's: [hypothesis] the hero's tactic is Follow Orders, so `func_ov024_021f8f20` (the tactics AI, which draws) does nothing for them. | read the party command's tactic call (`func_ov024_021f8f20`) |
| [battle.md:790](battle.md) | `[unknown]` | …every other draw in it is gated by a status). 6. The round counter goes up. [unknown] whether the round's end draws (status ticks at the end of the round, `func_ov000_0215e6e8`): none is modelled. | read `func_ov000_0215e6e8`'s draws |
| [battle.md:793](battle.md) | `[unknown]` | Not followed, [unknown]: what `func_ov000_0215b278`, `0215ae80`, `0215b5a0`, `0215ab88`, `0215b198`, `0215bbbc`, `0215bf5c`, `0215c2d0`, `0215c4cc` (called after each action) draw… | read the nested draws of `func_ov000_0215b278` and the eight neighbours |
| [battle.md:931](battle.md) | `[unknown]` | …records the kernel resolves. So no port path reaches a swap, and no vector or route battle can move. [unknown]: action 329's name (the `actname` string is empty) and what `func_0x02156558` reads;… | read `func_0x02156558` and the `actname` string |
| [battle.md:1001](battle.md) | `[hypothesis]` | …which is which is the wiki's reading, [hypothesis]); `0x18` a flag of the action record (`+0x0A` bit 0, [unknown] what sets it).… | read the heal and Zing call sites' `+0x1C` bits |
| [battle.md:1002](battle.md) | `[unknown]` | …`0x18` a flag of the action record (`+0x0A` bit 0, [unknown] what sets it).… | read the writer of the action record's `+0x0A` bit 0 |
| [battle.md:1025](battle.md) | `[hypothesis]` | …the page names them cannibox, mimic and Pandora's box ([hypothesis] for the mapping), and the same range never surprises in `encounter.rs`;… | ROM check of species 38–40's names (as `encyclopedia-audit.md` B22) |
| [battle.md:1032](battle.md) | `[hypothesis]` | …`NextRandomMax(100) < percentage` on the world's generator. Success ends the battle (`Fled`, no round). [hypothesis]: a failed flight costs the fleeing members their turn and the round goes on (the flight… | read `ov_026::021d8ba0` state 0xb's continuation |
| [battle.md:1040](battle.md) | `[hypothesis]` | …both multipliers taken as 1.0 ([hypothesis]). Drops (`func_ov023_021f454c`): once per kind (monster number in a group) in the order first beaten, rare then ordinary only if the rare did not land,… | read the writers of `[battle + 0x8e3c]`/`0x8e40` |
| [battle.md:1067](battle.md) | `[hypothesis]` | …The two fields' multiplayer meaning remains [hypothesis] (which member answers `func_02010088` and when);… | a multiplayer oracle (as `party.md` line 251) |
| [battle.md:1077](battle.md) | `[unknown]` | …counter (`PartyMember_AddBattleCounter`, `0x02053de0`, increments only when it is clear). Its meaning is [unknown] (`docs/re/party.md`).… | decompile the reward loop's `+0xA8` bit 0 (`party.md` line 437) |
| [battle.md:1096](battle.md) | `[unknown]` | …nothing in `dq9-app` sets that field yet (what grants the flag is [unknown]). Tests: `an_extra_pass_never_replays_a_certain_drop`,… | read the writer of the item-finder pass (`+0xA8` bit 0) |
| [battle.md:1105](battle.md) | `[unknown]` | …The facts, the disassembly and the open [unknown] (what bit 0 is) are in `docs/re/party.md` § "Sharing the experience".… | decompile the reward loop's `+0xA8` bit 0 (`party.md` line 437) |
| [battle.md:1238](battle.md) | `[hypothesis]` | …The added monster's HP is drawn by `InitMonsterBattleStatus` (`func_02089630`) from the world's generator: [hypothesis], the call into it was not read;… | read the backup handler's call into `func_02089630` |
| [battle.md:1256](battle.md) | `[hypothesis]` | …the caller's own side below half its HP (`func_ov024_021db358` returns HP / maximum), by `NextRandomMax`. [hypothesis] the comparison's direction: Ghidra loses it (`_fgeq`), the herb on a wounded ally is… | read `func_ov024_021db358`'s comparison (Ghidra loses it) |
| [battle.md:1274](battle.md) | `[unknown]` | …the weighted pick (`func_ov000_02154f30`) halves a member's weight under status `0x8000000`, not `+0x21` ([unknown] what sets `0x8000000`).… | read the writer of status `0x8000000` |
| [battle.md:1274](battle.md) | `[hypothesis]` | …halves a member's weight under status `0x8000000`, not `+0x21` ([unknown] what sets `0x8000000`). [hypothesis]: Defend costs no turn record and no draw, since the stance is taken up as the round begins;… | read the Defend command code |
| [battle.md:1346](battle.md) | `[unknown]` | …table (the object at `0x02108e10`, constructed by `__sinit_020e60f8`) registers the empty action 252 is [unknown]; if it does, the target-mode helper (`func_ov000_02171210`: its `+0x08` bits 8–9 are 2 and… | read `__sinit_020e60f8`'s action table |
| [battle.md:1349](battle.md) | `[hypothesis]` | …a turn spent for nothing ([hypothesis]). The app lists only a worn row whose action the kernel models, as it already lists only a held item that names one;… | read `func_ov000_02171210`'s target mode for action 252 |
| [battle.md:1382](battle.md) | `[unknown]` | …the bag is never read or changed by the app's battle item path. [unknown] why the confirmation singles out action 522 (Electro Light), which no item record carries. | read the confirm's action 522 special case |
| [battle.md:1473](battle.md) | `[unknown]` | …the AI's expected-damage estimate, but it was not read beyond the spot checks below, so its purpose is [unknown]. The spot checks agree with the handlers: ids 3 and 7 ×1.25, 4 and 9 ×0.75, 47 `5 + L/4`, 64… | read `ov_024::021fa7ec`'s use of the estimate |
| [battle.md:1485](battle.md) | `[unknown]` | …the family names are [unknown] (the action names hint at slimes for 0, dragons for 2 and plants for 5 only). | ROM check of `mon_data` `+0x0A` bits 7–10 against monster families |
| [battle.md:1509](battle.md) | `[unknown]` | …action's start (`[battle + 0x8e54]`) × 1.5, or × 1 when the actor's live record `+0x18` bit 9 is set ([unknown] what that bit is);… | read the writer and reader of `+0x18` bit 9 |
| [battle.md:1584](battle.md) | `[unknown]` | …what 44's `0xFFFF` and `HP − 1` mean for the action is [unknown] (probably a survive-at-1-HP outcome).… | read `ov_024::021de9dc`'s HP rule for `[battle + 0x8e94]` |
| [battle.md:1629](battle.md) | `[hypothesis]` | …zone load (`ov_017::021b790c` state 0 runs `func_02015438` in a loop while the zone's lock is held) [hypothesis]; the blacks are the stage's and the field's load times.… | a trace of `func_02015438`'s loop (as `battle-transition.md` line 174) |
| [battle.md:1663](battle.md) | `[hypothesis]` | …The gap's target is 4.0 + one minimum gap per interval, which the old [hypothesis] had right; what it lacked was the five-kind narrowing and the integer fx12 rounding (a width of 1.0 becomes 2867/4096 with… | none: the line records the old hypothesis as confirmed |
| [battle.md:1668](battle.md) | `[unknown]` | [unknown]: which scripts call `ov_000::02167e6c` (none in the corpus's `calls.txt`);… | find the callers of `02167e6c` and read `ov_025::021d8c30`'s flag write |
| [battle.md:1678](battle.md) | `[hypothesis]` | - [hypothesis] the two draws BattleEmulator spends before every action are `func_ov000_0215fbe0` (`NextRandomBetween(3, 4)` then `NextRandomBetween(6, 8)`, drawn on… | read `func_ov000_0215fbe0`'s call at `0215440c` |
| [battle.md:1684](battle.md) | `[unknown]` | …`Battle` draws them. - [unknown] what follows the wake roll in the original: the monster's provocation draws (`func_ov024_021eb08c`: `NextRandomMax(100)` per opposing combatant when the… | read the rest of `ResolveAction` (`0x021ed48c`–`0x021ed564`) |
| [battle.md:1692](battle.md) | `[hypothesis]` | `special charge` and `rage` draws are the oracle's modelling of those and are not compared. - [hypothesis] the group spells' per-target draws (die, accuracy, amount per target, one critical for the action):… | a capture or oracle of a group spell's per-target draws |
| [battle.md:1695](battle.md) | `[unknown]` | and cannot check it. - [unknown] `GetAttackBaseDamage`'s blow multiplier (`Amount::Blow::multiplier`, 1.0 for the plain Attack): which field of the action holds it. | read `GetAttackBaseDamage`'s multiplier source |
| [battle.md:1697](battle.md) | `[unknown]` | …which field of the action holds it. - [unknown] the accuracy roll's remaining statuses and traits (the party trait's die of 4). | read `RollAccuracy`'s `+0x18` bits `0x800`/`0x40` and `func_02089174`'s callers |
| [battle.md:1702](battle.md) | `[hypothesis]` | Dazzle's die of 8 and a monster's scaling accuracy are modelled. - [hypothesis] Defend's absence of a turn record and of draws: the stance is taken up as the round begins (the wiki's reading of the… | read the Defend command code |
| [battle.md:1704](battle.md) | `[hypothesis]` | round begins (the wiki's reading of the command), but the command code was not read. - [hypothesis] a call for backup's new HP is drawn from the world's generator by `func_02089630`;… | read the call into `func_02089630` from `func_0x02161380` |
| [battle.md:1711](battle.md) | `[hypothesis]` | first, three-status loop. - [hypothesis] a scaling accuracy's critical does not land outright: `RollAccuracy` returns 1 before the multiplier when the target's resistance is above 0 and the cast… | read `0x02156a90`'s neighbourhood in `RollAccuracy` |
| [battle.md:1715](battle.md) | `[hypothesis]` | where the model still rolls). - [hypothesis] the medicinal herb's handler uses "below half its HP";… | read `func_ov024_021db358`'s comparison (Ghidra loses it) |
| [battle.md:1717](battle.md) | `[hypothesis]` | comparison's direction (`_fgeq`), and the wounded-ally reading is the only sensible one. - [hypothesis] the combo counter's stepping (`Battle::step_combo`) is the wiki's reading of `func_ov024_021ea584` and… | read `func_ov024_021ea584` and `func_ov000_0215cd80` |

## [bottom-screen.md](bottom-screen.md) — 22 markers

| Line | Marker | What the note says | What would settle it |
|---|---|---|---|
| [bottom-screen.md:8](bottom-screen.md) | `[hypothesis]` | …Data, code and layout below were checked on this ROM; [hypothesis] and [unknown] mark what was not. | none: the line states the note's notation, not an open question |
| [bottom-screen.md:8](bottom-screen.md) | `[unknown]` | …Data, code and layout below were checked on this ROM; [hypothesis] and [unknown] mark what was not. | none: the line states the note's notation, not an open question |
| [bottom-screen.md:77](bottom-screen.md) | `[hypothesis]` | …and the map the field shows is the `.obg` picture of `minimap.gp2` (format in the wiki's *Mini-Map* note). [hypothesis] that the field picks mode 0 rather than 1/3;… | resolve the field task's indirect calls to the mode setter |
| [bottom-screen.md:86](bottom-screen.md) | `[unknown]` | …party order `GameState+0x397c`, count `+0x3980`; per-member colour \| capture + decomp; colour source [unknown]; the port uses the file's palette slots 0–3 (blue, green, pink, orange) [hypothesis] | a capture of the party strips' colours; the per-member colour code |
| [bottom-screen.md:86](bottom-screen.md) | `[hypothesis]` | …the port uses the file's palette slots 0–3 (blue, green, pink, orange) [hypothesis] | a capture of the strips' palette slots (the file's 0–3) |
| [bottom-screen.md:87](bottom-screen.md) | `[unknown]` | …position, projected by the `.bmmp` scale/corner \| hero and members' x/z \| wiki + capture; colour choice [unknown]; the port draws cells 3..7 at the leader's position then each companion's own… | a capture of the dots' colours and the 5th argument's selection code |
| [bottom-screen.md:88](bottom-screen.md) | `[hypothesis]` | …(`1` in the Observatory capture) \| `tmap_field_obj.NCER`/`.NCGR`/`.NCLR` or the same cells as the tab [hypothesis] \| x≈0..24, y≈3..19 (Observatory capture) \| map id \| capture only | a capture or the drawing code identifying the badge's cells |
| [bottom-screen.md:89](bottom-screen.md) | `[unknown]` | …`marker0`–`4`'s role [unknown] | find a module naming `marker0`–`marker4` (as `minimap.md`) |
| [bottom-screen.md:125](bottom-screen.md) | `[unknown]` | "X Menu" affordance \| shows that X (or a touch) opens the field menu \| not identified as a function [unknown]; drawn in the field's engine-A BG1/BG2, whose screens are cleared at field exit… | identify the menu affordance's drawing function (not identified yet) |
| [bottom-screen.md:125](bottom-screen.md) | `[unknown]` | …screens are cleared at field exit (`LoadToMainBG{1,2}{Character,Screen}Data`, `ov_017::021b1c..`); asset [unknown] \| top-right: the label ("×" icon then "Menu", white on a dark rim) x 214..243, y 28..35 on… | identify the label's asset in the ROM |
| [bottom-screen.md:125](bottom-screen.md) | `[unknown]` | …code path of the text/icon [unknown] | read the code path of the label's text and icon |
| [bottom-screen.md:126](bottom-screen.md) | `[unknown]` | Stylus hand \| white gloved pointer at the touch point / on the Menu affordance \| [unknown] (a game sprite, not melonDS's mouse) \| 16×16 around the touch point;… | a capture isolating the stylus hand, or its asset in the ROM |
| [bottom-screen.md:130](bottom-screen.md) | `[unknown]` | …whether it is hidden by the window or by the map is [unknown]. | a capture with the window open and closed on the same map |
| [bottom-screen.md:140](bottom-screen.md) | `[hypothesis]` | …a 16:9 field has no DS screen shape [hypothesis]) — and a tap on the other LCD, the letterbox or a black margin does nothing. | a hosted-page capture in the 16:9 layout |
| [bottom-screen.md:148](bottom-screen.md) | `[unknown]` | …Either way the tap was outside the window, so the whole 3D screen is the target; the exact point is [unknown], and reading the touched row of a prompt is not established and is not done.… | a capture of the tap that opened the menu, with its coordinates |
| [bottom-screen.md:150](bottom-screen.md) | `[hypothesis]` | …Without a window, a tap on the label's measured rectangle (x 213..243, y 27..35, [hypothesis]: the game's own rectangle `TestHoldInRectangle` `0x02012744` was not resolved for it) opens the field menu… | resolve `0x02012744` against the label's rectangle |
| [bottom-screen.md:155](bottom-screen.md) | `[unknown]` | …Neither the label nor the stylus hand is drawn: their asset is [unknown], and `bg1`/`bg2` are not modelled, so an invention would replace a missing element rather than reproduce one.… | identify the label and hand assets (as line 125) |
| [bottom-screen.md:193](bottom-screen.md) | `[unknown]` | …Menu affordance and touch on the field: draw "X Menu" (asset still [unknown]) and hit-test the touch rectangle;… | identify the `X Menu` asset (as line 125) |
| [bottom-screen.md:198](bottom-screen.md) | `[unknown]` | …rectangle, the camera drag suppresses it, and neither the label nor the hand is drawn (their asset stays [unknown], § 2.2 "Touch in the port"). | identify the label and hand assets (as line 125) |
| [bottom-screen.md:206](bottom-screen.md) | `[unknown]` | …step 5's assets stay [unknown], so its label and stylus hand are not drawn. | identify step 5's assets (as line 125) |
| [bottom-screen.md:256](bottom-screen.md) | `[hypothesis]` | …whether the field's areas always take the mode-0 loader stays the previous [hypothesis]. Modes 1 and 3 are read and modelled in `map_screen::View` (`re/minimap.md` § 4.3);… | same as line 77: the field's mode-0 loader |
| [bottom-screen.md:267](bottom-screen.md) | `[hypothesis]` | …the port hit-tests the label's measured box (a decision, [hypothesis]), not the game's own rectangle (`TestHoldInRectangle` `0x02012744` was not resolved for it). | resolve `0x02012744` and the game's own rectangle |

## [characters.md](characters.md) — 32 markers

| Line | Marker | What the note says | What would settle it |
|---|---|---|---|
| [characters.md:103](characters.md) | `[unknown]` | …the other writers (`ov_017::021a1284`, `ov_017::021c0850`, `ov_017::021b1564`, `ov_011::02184cc0`, role [unknown]). [hypothesis] `TestFlags00(0x1000)` is zero: this flag is not modelled, so bit 0 always… | read `ov_011::02184cc0`'s role |
| [characters.md:103](characters.md) | `[hypothesis]` | …(`ov_017::021a1284`, `ov_017::021c0850`, `ov_017::021b1564`, `ov_011::02184cc0`, role [unknown]). [hypothesis] `TestFlags00(0x1000)` is zero: this flag is not modelled, so bit 0 always suffices and the… | read the writer of flag `0x1000`, or a state where it is set |
| [characters.md:105](characters.md) | `[hypothesis]` | …is not modelled, so bit 0 always suffices and the rebuild happens even before a chained event (native 538). [hypothesis] a chained event reads back its own record (`+0x50`): the application decides on the… | read the event-end rebuild's own record read (`+0x50`) |
| [characters.md:122](characters.md) | `[unknown]` | 4 \| `+3` \| [unknown] (0, 1 or 2) | ROM check of NPC table field `+3` across the data |
| [characters.md:210](characters.md) | `[unknown]` | …shared `data/chara_sub/s069.chr` object, at NPC scale [unknown] | read native 16's scale use (`+0x48`, flag `0x2000`) |
| [characters.md:211](characters.md) | `[unknown]` | 18 \| `0x0206d744` \| NPC, n, (f) \| `+0xa` bits 3–5 = n, `+0x60` = f × 4096 [unknown] | read native 18's `n` and `f` fields |
| [characters.md:213](characters.md) | `[unknown]` | 20 \| `0x0206d8f8` \| NPC, f1, f2, f3 \| `+0x5c` = (f2, 0, f3, f1) × 4096 [unknown] | read native 20's field `+0x5c` |
| [characters.md:292](characters.md) | `[hypothesis]` | …in NPC `.chr` files they designate slices of an old single animation (`walk` 10–18, `step_left` 10–14…) [hypothesis]. `Motion::advance`. | a capture of an NPC's slice animation (`walk` 10–18) |
| [characters.md:302](characters.md) | `[unknown]` | …adds a mark at the head of the motion's list [unknown] | read `0x6a`/`0x6c`'s list insert |
| [characters.md:335](characters.md) | `[unknown]` | …the game ties them to another item's part [unknown]; we fall back to the `p_p090` underwear. | read the item-to-part mapping for the 14 preset ids |
| [characters.md:352](characters.md) | `[hypothesis]` | …the colour is the save's hair colour [hypothesis], wiki: "INFERRED"), colour 0 by default. | a capture of the hair texture's colour source |
| [characters.md:381](characters.md) | `[unknown]` | `0x69` \| `0x02099ca0` \| `0x02109a50` \| 1 \| [unknown] reader | find the reader of table `0x02109a50` |
| [characters.md:418](characters.md) | `[unknown]` | Where `kind` comes from (the former [unknown]). `func_020730e0` reads the part's worn item id (`func_02072afc` builds eleven halfwords from the equipment block `+0x488` of the character: part 0 armour… | none: resolved in the note (`func_020730e0` reads it) |
| [characters.md:499](characters.md) | `[unknown]` | …No melonDS capture of the same save was taken; the remaining difference to the DS is unmeasured [unknown]. | a melonDS capture of the same save's palettes |
| [characters.md:501](characters.md) | `[unknown]` | Not modelled / [unknown]. | none: section header; each limit below is separate |
| [characters.md:545](characters.md) | `[hypothesis]` | …we take `n`, the one that moves the character the least (wiki) [hypothesis]; "per motion" playback (`AdvanceAnimations_v1`, loop over `[0, frames − 1[`).… | a capture comparing the three `stand` packages |
| [characters.md:557](characters.md) | `[hypothesis]` | …9006 (male presets from `charapreset.bin`), skin tone 3, Celestrian outfit from the start of Angel Falls [hypothesis]: celestial costume 13007, celestial stockings 16215, celestial shoes 17120 and halo 12805.… | a new-game capture of the hero's starting outfit |
| [characters.md:578](characters.md) | `[unknown]` | …case 2 \| 5 \| face offset preset, `+0xda4` \| not stored (preview sprite offset, `ov_009::02188bf8`); meaning [unknown] | read `ov_009::02188bf8`'s per-sex offset table |
| [characters.md:623](characters.md) | `[unknown]` | …what chooses it is [unknown]. | read `ov_009::0218454c`'s caller |
| [characters.md:642](characters.md) | `[unknown]` | …a stored space would truncate the name, so the port offers none (the original's key layout with a space is [unknown]). | read the keyboard PAK's layout (`+0xc4`) |
| [characters.md:654](characters.md) | `[unknown]` | …What triggers the `0xd95` mode flag (the chapter, or creating a party member rather than the hero) is [unknown]. | a capture of party creation, or `0xd95`'s caller |
| [characters.md:656](characters.md) | `[unknown]` | [unknown] — `ov_009::02188bf8`'s per-sex offset table at `0x02188c28`, the meaning of the `+0xda4` face-offset page, the word list `ov_009::02189a4c` loads from two… | read `0x02188c28`, the face-offset page, the name filter and the PAK |
| [characters.md:671](characters.md) | `[unknown]` | …the `kind` of the other body parts, part 4's byte-16 write and hair colours stay [unknown] (see there). | a capture of the hair palettes' source |
| [characters.md:731](characters.md) | `[hypothesis]` | …point and gives it the guest the latest rule introduced at or before its step (`guest::introduced_by`; [hypothesis]: the order of the events of one step is not in the data;… | read the step's event order in the trigger data and `Event::Ended` |
| [characters.md:735](characters.md) | `[unknown]` | `the_guest_of_the_party_stands_in_cast_mode_10_and_plays_his_motions`. - [unknown]: the guest's other places (field walking, battles) and what `Guest_LoadTask` does with record fields 3 onwards (`+0x10`… | read `Guest_LoadTask`'s record fields 3 onwards |
| [characters.md:878](characters.md) | `[unknown]` | …the tasks that take the screen (draw only the flagged entries and the sprites' texture staging stops), role [unknown]. | read the draw's consumer of `NpcTable+0x98` bit 1 |
| [characters.md:884](characters.md) | `[unknown]` | …whether the object keeps it is [unknown]. | a capture of a script-coloured NPC after the scene ends |
| [characters.md:918](characters.md) | `[hypothesis]` | …party guest, and `14670` and `14740` are played by the report at a story point where the map has the NPC, [hypothesis] which the game's own point does not.… | the game's own story point for `14670`/`14740`, or a capture |
| [characters.md:927](characters.md) | `[unknown]` | …experiment, the fix and the scenes covered are in `docs/re/g3d.md` § Billboards and `docs/app/events.md`. [unknown] still: which scene shows the benevolessence itself (22159): 21510's sparkle… | the user's confirmation, or a capture of 21510/21595/1330/1340 |
| [characters.md:979](characters.md) | `[hypothesis]` | …No visible defect was observed, so they are left as they are [hypothesis]: the same order mismatch applies. | a capture of a bone camera's frame against the model |
| [characters.md:986](characters.md) | `[unknown]` | …The cause of that offset between `present`'s snapshot and the hero position is [unknown] and not fixed here;… | trace the snapshot ordering in `app/draw.rs::present_frame` |
| [characters.md:987](characters.md) | `[unknown]` | …whether the original draws both rings is [unknown]. | a DS capture of the two rings during the flight |

## [dialogue.md](dialogue.md) — 7 markers

| Line | Marker | What the note says | What would settle it |
|---|---|---|---|
| [dialogue.md:404](dialogue.md) | `[hypothesis]` | …the enhanced canvas has no DS viewport and maps proportionally [hypothesis]. The sheet's corner is `(−12, −62)` DS pixels from that point, one texel being one DS pixel at 192 lines (so the enhanced HUD… | a hosted-page capture comparing the HUD's position with the DS's |
| [dialogue.md:423](dialogue.md) | `[hypothesis]` | [Hypothesis], not read from a capture: the 60 ticks are counted one per 60 Hz step (the original counts `GetTickCount` deltas and 2 per 30 Hz update in the window);… | a frame capture of a tagged line's 60 ticks in the original |
| [dialogue.md:558](dialogue.md) | `[hypothesis]` | `<END>` / `<END_R_TURN>` or no tag at all (the stream buffer is filled with `0xFF01`, [hypothesis] for "no tag") \| 0 \| the key \| `+0x1958 = 5`, minus 2 per update: closes (`0x02043214`, `+0x19bd` = 0) 6… | read the stream filler/writer, or capture a line with no closing tag |
| [dialogue.md:575](dialogue.md) | `[hypothesis]` | …the sprite (`arrow2.spr`) and the corner position of `dq9-app` stay [hypothesis] (a bigger triangle at the window's right, where the original's is small and centred).… | a DS capture of `arrow2.spr` and its corner position |
| [dialogue.md:677](dialogue.md) | `[hypothesis]` | …a second press while a page types showed the page at once, [hypothesis] the most likely cause of "too fast").… | a DS capture of a second press while a page types |
| [dialogue.md:721](dialogue.md) | `[hypothesis]` | …a tagged line the cast places), and the 60 ticks counted per 60 Hz step and the sheets' single frame are [hypothesis]. `--screenshot`'s preview feeds the same camera: `native.rs::write_png` calls… | a capture of a tagged line's ticks and sheet frames in the original |
| [dialogue.md:735](dialogue.md) | `[unknown]` | …`App::load_map` builds a new scene, so which load path keeps the scene is [unknown]. | a capture of an open conversation cut by a map load; compare `App::load_map` with the original's path |

## [dq9recompiled.md](dq9recompiled.md) — 5 markers

| Line | Marker | What the note says | What would settle it |
|---|---|---|---|
| [dq9recompiled.md:290](dq9recompiled.md) | `[hypothesis]` | (`0x020417c0`), the inline choice list (`0x02044540` → `0x0205c97c`) and the prompt. [hypothesis] it is the window's whole 2D draw, glyphs being only one part;… | read the caller `0x0202f414` and the window's other draw parts before renaming the function |
| [dq9recompiled.md:295](dq9recompiled.md) | `[hypothesis]` | …the source's "live" is the `0x800` one. [hypothesis] bit `0x100` means "in the active battle/party" and `0x800` "allocated";… | a test with a member in and out of the active party reading bits `0x100` and `0x800` |
| [dq9recompiled.md:302](dq9recompiled.md) | `[hypothesis]` | …treat the 30 Hz reading as a source reading, hence [hypothesis] as a cadence fact until the check runs. | the continuous melonDS measurement of `Field::step`'s four calls (8 VBlanks) promised in `movement.md` |
| [dq9recompiled.md:310](dq9recompiled.md) | `[hypothesis]` | …`ctx+0x3b4/0x3b8/0x3c4/0x3c8` \| `dq9-app` loop, `docs/architecture.md`; closes the cadence [hypothesis] | the same main-loop cadence measurement (`ov_017::0218b710`, `ctx+0x3b4/0x3b8/0x3c4/0x3c8`) |
| [dq9recompiled.md:409](dq9recompiled.md) | `[hypothesis]` | …the split's multiplayer meaning is [hypothesis] | a multiplayer oracle (as `party.md` line 251) |

## [encounter.md](encounter.md) — 25 markers

| Line | Marker | What the note says | What would settle it |
|---|---|---|---|
| [encounter.md:25](encounter.md) | `[hypothesis]` | …No license: facts only, never copied, and [hypothesis] here until re-checked on our ROM (`external-resources.md`). | none: the line states the note's notation, not an open question |
| [encounter.md:38](encounter.md) | `[hypothesis]` | …and the battle's memory of species is not implemented (no address cited, [hypothesis] that chapter 2's groups fit).… | measure the chapter-2 companies' monster memory (R12) |
| [encounter.md:39](encounter.md) | `[unknown]` | …The page's Hoimi counts at a battle's start ([unknown]) are not measured against our draw order. | a capture's Hoimi accounting (R15) |
| [encounter.md:106](encounter.md) | `[hypothesis]` | …Nothing spawns until the party has stepped once since the map was entered ([hypothesis]: on a fresh `F02` arrival nothing spawned for 40 s of standing, and the first spawn came 2 frames after the first… | a longer fresh `F02` run with the spawn timer logged |
| [encounter.md:108](encounter.md) | `[unknown]` | …2 frames after the first position change, although the slot's timer was already past 40 s; the cause is [unknown], `+0x160` below is compatible.… | read the spawn timer's `+0x160` use |
| [encounter.md:138](encounter.md) | `[unknown]` | …the writer of that pair is [unknown]. The field guest is not one of the slots: it is character `0xce`, outside `0..3`, and `Party_Place` (`ov_017::0219c598`) places it at the party's own… | read the guest's membership test (`0x02073e0c`) |
| [encounter.md:166](encounter.md) | `[hypothesis]` | …`+0x140` with 99 and −99, and −99 never matches a byte, so metal monsters have no special flee test [hypothesis]. | read the flee test's special cases, or a capture against metal monsters |
| [encounter.md:221](encounter.md) | `[hypothesis]` | …its only callers `021c35ac` and `021c36a0`, routines that also reset the scene, but not *their* caller ([hypothesis]: the field entry) | trace `021c35ac`/`021c36a0`'s caller |
| [encounter.md:251](encounter.md) | `[unknown]` | …Which flags `+0x24`/`+0x25` are is [unknown]: "escape" is the reading of the whole condition, not a named flag, and the challenger could not decide whether the escape empties the battle's party list… | read `02163c80`'s condition and the flag it tests |
| [encounter.md:253](encounter.md) | `[hypothesis]` | …empties the battle's party list (that is what would make `func_02086b98` return 1), so the reading stays [hypothesis]. The port's `BattleResult::Won`/`Fled`/`Lost` carries the verdict, and only `Fled`… | read `func_02086b98`'s condition |
| [encounter.md:303](encounter.md) | `[hypothesis]` | …Which of several stacked floors the game keeps is [hypothesis] (the highest). | a capture on a multi-floor cell |
| [encounter.md:309](encounter.md) | `[unknown]` | …the party's field places are kept and restored. [unknown] how the list of "others" is built: the encounter check stops at the first roamer touched, and the list read at `+0xf78` of the battle context is… | read the encounter check's roamer list build |
| [encounter.md:337](encounter.md) | `[hypothesis]` | …The escape reading of `02163c80` is a [hypothesis] too. | read `02163c80`'s condition |
| [encounter.md:348](encounter.md) | `[unknown]` | …179/202, 208/222, 353/388, 91/100, 53/56 challenger's), so the game keeps it differently ([unknown] how: it changes while walking, not at each update).… | read the game's leader-node update while walking |
| [encounter.md:355](encounter.md) | `[unknown]` | …spawn came 2 frames after the first position change, although the slot's timer was already past 40 s. Cause [unknown]: the party block (`func_02073dfc`) does not vary with the standing time, and the… | a longer fresh `F02` run logging `func_02073dfc` |
| [encounter.md:363](encounter.md) | `[hypothesis]` | …a roamer slows when turning like the hero, the wall test of `0x020322c0`, and the alpha steps of a fade are [hypothesis]. The story-flag range of `0x02073d54`, A-button contacts (`+0xbe == 2` objects),… | a capture of the contact and fade alpha steps |
| [encounter.md:375](encounter.md) | `[unknown]` | …spawn, `ov_017::021a2128`). The port draws nothing there (`app/roaming.rs` sets the model only). Not read [unknown]: which sheet `+0x31f0` holds and what texture 0 shows;… | read the sprite sheet at `+0x31f0` (`func_02076cc4`) |
| [encounter.md:376](encounter.md) | `[hypothesis]` | …Not read [unknown]: which sheet `+0x31f0` holds and what texture 0 shows; [hypothesis]: the mark over a monster that has seen the party (the state, its 226 ms and the bounce fit).… | a capture of a roamer that has seen the party |
| [encounter.md:443](encounter.md) | `[unknown]` | …The earlier "2 of 257 [unknown]" and its 2 % tolerance were a flaw of the test's draw 0, not a game behaviour: the game's node reproduces all of them | none: the line records a fixed test artifact (257/257) |
| [encounter.md:444](encounter.md) | `[hypothesis]` | (c) roamer states \| confirmed for 0, 1, 2, 3, 6, 7, 10 with each update's own `dt`; [hypothesis] for 4, 5, 11, 12 (never seen) \| 0→1 only at an update with reading + `dt` ≥ 1001 (author 252 changes,… | observe roamer states 4, 5, 11 and 12 |
| [encounter.md:445](encounter.md) | `[hypothesis]` | …12/236 in B2, 3/94 in C, 1/41 in F. The author's log has no `near.tsv`, so only the first half runs on it. [hypothesis] for the 126° facing threshold and the surprise roll: of the author's 19 first battle… | more battle screens from a run, and the facing rule's code |
| [encounter.md:447](encounter.md) | `[hypothesis]` | (e) company \| [hypothesis] \| all 19 fights of the author's run show one monster (`battles.png`);… | an oracle fight with two or more monsters |
| [encounter.md:448](encounter.md) | `[hypothesis]` | (f) stage \| [hypothesis] \| not checked on `F02` or `F38` (the screens show the field backdrop) | a capture of the stage on `F02`/`F38` |
| [encounter.md:449](encounter.md) | `[unknown]` | (g) others in the fight \| [unknown] \| no fight had a second monster, so there was nothing to pull in | a fight with a second monster |
| [encounter.md:521](encounter.md) | `[hypothesis]` | …The party, drops and story triggers are settled only by `settle_battle`, so a contact pays once. [hypothesis]: the field log has only won contacts, whose `after_contact` still shows the roamer in state 9… | a lost or fled contact in the field log |

## [encyclopedia-audit.md](encyclopedia-audit.md) — 13 markers

| Line | Marker | What the note says | What would settle it |
|---|---|---|---|
| [encyclopedia-audit.md:10](encyclopedia-audit.md) | `[hypothesis]` | …every claim below is restated in our words, no prose or table is copied, and a claim is [hypothesis] until we re-check it on the ROM or in its function — "agrees" below means *our* code or *our*… | none: the line states the note's notation, not an open question |
| [encyclopedia-audit.md:68](encyclopedia-audit.md) | `[hypothesis]` | …The species-to-name mapping is the site's [hypothesis]; species 38–40 are the same three our encounter code never lets surprise the party (`encounter.rs:33`) \| none | ROM check of species 38, 39 and 40's names in the monster table |
| [encyclopedia-audit.md:75](encyclopedia-audit.md) | `[unknown]` | …a heal in a fight with an armed monster would draw in the original where the kernel does not ([unknown] for our actions' `+0x1C` bits 19–31) | a heal in a fight with an armed monster, in the original; and our actions' `+0x1C` bits 19–31 |
| [encyclopedia-audit.md:77](encyclopedia-audit.md) | `[hypothesis]` | …`ghidra-xp-helpers.txt`) is [hypothesis] "turns alive" \| none \| Update 2026-11-17 (`j4-xp-wire`): refuted — the counter counts command passes of every present slot, not turns alive;… | the second per-member float's writer `0x02053dfc` (`0x02053dd0` is refuted, line 234) |
| [encyclopedia-audit.md:95](encyclopedia-audit.md) | `[hypothesis]` | …Our port is faithful to the address \| `company_stays_within_its_bounds`; the company is [hypothesis] against the oracle (all observed fights were one monster) | an oracle fight with two or three monsters on land |
| [encyclopedia-audit.md:99](encyclopedia-audit.md) | `[hypothesis]` | …none cited \| absent \| not implemented; for chapter 2 the drawn companies are all [hypothesis] small enough to fit (the page's largest share is 96 KB, and no chapter-2 species is near it) \| none | measure the chapter-2 companies' monster memory (R12) |
| [encyclopedia-audit.md:102](encyclopedia-audit.md) | `[unknown]` | …at the contact (`encounter.rs:843`), the HP per monster at the battle's build (`battle/setup.rs:355`) \| [unknown]: our draw counts along table B are not measured against the original, so the page's… | compare our table-B draw counts with a capture's Hoimi accounting |
| [encyclopedia-audit.md:113](encyclopedia-audit.md) | `[unknown]` | …Whether a chapter-2 reachable weapon carries one is [unknown] \| none | ROM check of chapter-2 weapons' `itembtlprm` added-effect fields |
| [encyclopedia-audit.md:192](encyclopedia-audit.md) | `[unknown]` | …The field menu's own no-effect rule stays [unknown] (`facility.md`). | `facility.md`'s field-menu rule, or a capture of a no-effect item use |
| [encyclopedia-audit.md:233](encyclopedia-audit.md) | `[unknown]` | - The exact spawn block's field test (`*param_1 == member's field`) and whether a guest counts as a member ([unknown]; `0x02073e0c` iterates the four party slots of `GetPartyMemberByIndex`). | read `0x02073e0c`'s spawn-block test for a guest slot |
| [encyclopedia-audit.md:234](encyclopedia-audit.md) | `[hypothesis]` | …- The "turns alive" factor's writer ([hypothesis]: the counter `0x02053dd0` bumps).… | none: refuted on 2026-11-17 (`j4-xp-wire`); the line keeps the record |
| [encyclopedia-audit.md:235](encyclopedia-audit.md) | `[unknown]` | …- The company's draw accounting against the Hoimi table (R15, [unknown]). | a capture's Hoimi accounting (same as line 102) |
| [encyclopedia-audit.md:236](encyclopedia-audit.md) | `[hypothesis]` | …- The battle memory's size for chapter-2 species (R12, [hypothesis] no effect). | measure the chapter-2 companies' memory (as R12) |

## [facility.md](facility.md) — 18 markers

| Line | Marker | What the note says | What would settle it |
|---|---|---|---|
| [facility.md:135](facility.md) | `[hypothesis]` | …A shop's rate multiplies what it asks ([hypothesis]: the wiki leaves open whether it also touches what a shop gives, which this model does not). | read the shop code's rate application, or a capture of a sale's give with a rate |
| [facility.md:140](facility.md) | `[unknown]` | …one stack, and refuses a quantity past 99, a price past the gold, or a stack that will not fit the bag — [unknown] whether the game offers a partial purchase instead.… | a DS capture of buying past the gold, 99 or the bag's space |
| [facility.md:253](facility.md) | `[hypothesis]` | …Purification clears the poisoned bit (its line 1041 says poison; [hypothesis] that this is its whole effect).… | read `func_02048150`'s full status clear, or a capture |
| [facility.md:265](facility.md) | `[hypothesis]` | …with the experience wanted when the next level's row is above the member's experience, 1022 at level 99, [hypothesis] 1023 when the experience for the next level is already held (the level is taken after… | a DS capture of Divination with the experience already held |
| [facility.md:338](facility.md) | `[unknown]` | …- not modelled: the confession trigger 0xC (no consumer of it is known: [unknown]), the 60-frame hold before the write (the write is synchronous and 100 stays up until a key), the link-session variants… | read the consumer of trigger `0xC` |
| [facility.md:442](facility.md) | `[hypothesis]` | …so the vault can hold at most 999,999,000 after a deposit, and the door at 999,999,000 already refuses. [hypothesis] whether the cartridge's own account word can ever exceed that (a save edited above it… | an edited save above the cap, or the cartridge's own check |
| [facility.md:451](facility.md) | `[unknown]` | …Which of Up/Down is +1 and whether the cursor wraps round the columns are [unknown] (the widget `func_0205bf58`/`func_0205d794` was not read): the port has Up = +1 and no wrap… | read `func_0205bf58`/`func_0205d794`'s key handling |
| [facility.md:519](facility.md) | `[hypothesis]` | …The three-value records have no position: value 2 is the room's cabinet less one in the village ([hypothesis], wiki *Treasure*, § Layout). | a capture or record where the cabinet is opened |
| [facility.md:579](facility.md) | `[hypothesis]` | …says the first learned panel's `str_gskl` line (`<ACTOR>`, `<val_1>`, `<str_2>` and `<str_3>` resolved, [hypothesis] for the last two;… | ROM check of the `str_gskl` lines' tags |
| [facility.md:595](facility.md) | `[hypothesis]` | …square and within a right angle of the hero's facing (`treasure::nearest`), earlier in file order on a tie. [hypothesis]: the cartridge reaches a container as an examine object;… | a capture of the container's examine range |
| [facility.md:607](facility.md) | `[hypothesis]` | …A cupboard's record has three values and no position; the cabinet join is [hypothesis], so those records are counted in the load line and never reachable. | same as line 519: the cabinet join |
| [facility.md:612](facility.md) | `[hypothesis]` | …`0x020741e0`) at the open, the same choice as the field's item and spell actions; the generator is [hypothesis] (the core rule, § "The random tables" and its two open questions).… | a draw-stream comparison of a container open with the field's other actions |
| [facility.md:672](facility.md) | `[hypothesis]` | …Whether the cartridge's field menu passes a world or battle generator is [hypothesis]; the app's shared-generator wiring is an implementation choice.… | read `func_020ddcbc`'s caller in the field menu's item path |
| [facility.md:734](facility.md) | `[unknown]` | …A partial purchase is still [unknown] and is not offered. | a DS capture of buying past the gold, 99 or the bag's space |
| [facility.md:749](facility.md) | `[hypothesis]` | …Divination is free, shows its 1021/1022/1023 notice (1023 [hypothesis]) and returns to the service row;… | a DS capture of Divination with the experience already held |
| [facility.md:802](facility.md) | `[hypothesis]` | …the window is the notice's geometry [hypothesis]. The gold halving has no line (above). | a DS capture of the notice window's geometry |
| [facility.md:817](facility.md) | `[unknown]` | …own, like every facility screen here), and the amount window's Up/Down direction and column wrap, which are [unknown]. No bank is reachable in the chapter 2 area the port plays (the bank line exists for… | read `func_0205bf58`/`func_0205d794`'s key handling |
| [facility.md:837](facility.md) | `[hypothesis]` | …wiki names `func_02032370(100)` and `docs/re/encounter.md` reads that function as the C library's `rand`. [hypothesis]: which of the two the cartridge drains is open. | a draw-stream comparison (as line 612) |

## [field-camera.md](field-camera.md) — 8 markers

| Line | Marker | What the note says | What would settle it |
|---|---|---|---|
| [field-camera.md:16](field-camera.md) | `[hypothesis]` | …the field the earlier note called "orientation on the world map" [hypothesis] is read here as the camera's home yaw);… | a DS capture of `Zone3D+0x40` (`maplist9` value 13) against the camera yaw |
| [field-camera.md:44](field-camera.md) | `[unknown]` | …goes to the hero, not the camera), a `.bmbl` camera zone (nothing in `ov_017::0219e384` reads one; [unknown] what sets `+0x70/+0x74/+0x78` to `0x8000/0x17000` in 24 `X01M03` and 12 `X01M09` states while… | trace an `X01M03`/`X01M09` entrance with an event camera enabled |
| [field-camera.md:46](field-camera.md) | `[hypothesis]` | …`X01M03` and 12 `X01M09` states while `+0x224/+0x228` stay at `0x7999/0xe000`, an event or scripted camera [hypothesis]), the map record's lock bit (`FieldCamera_ApplyMapLock` only decides whether `L`/`R`… | an event-camera capture on `X01M03`/`X01M09` |
| [field-camera.md:57](field-camera.md) | `[hypothesis]` | their byte is 0. `ov_017::0219e384` also clears the byte when `GameResources+0x42e9` is set. [hypothesis] the caller is a same-place reload such as the battle return;… | a capture of a battle return or time-of-day reload clearing `Save_Warp+0x6e` |
| [field-camera.md:61](field-camera.md) | `[unknown]` | …a store of `0x40` to a warp-like record exists in `ov_003` (not traced), [unknown] which path sets it;… | trace `ov_003`'s store of `0x40` into a warp-like record |
| [field-camera.md:70](field-camera.md) | `[unknown]` | …whether it re-homes the yaw at an event start is [unknown] for the port, so cutscenes are unchanged. | a capture of the yaw at an event camera's start |
| [field-camera.md:80](field-camera.md) | `[hypothesis]` | All of them take the same path ([hypothesis]: the warp builders above all fill `Save_Warp`, whose pending byte `+2` starts `Field_EnterMap`;… | trace the remaining warp builders' callers |
| [field-camera.md:134](field-camera.md) | `[hypothesis]` | …The yaw of `M01` is [hypothesis] (code plus the parsed map list;… | a DS state on `M01` (none exists) or a capture of the camera there |

## [g3d.md](g3d.md) — 7 markers

| Line | Marker | What the note says | What would settle it |
|---|---|---|---|
| [g3d.md:176](g3d.md) | `[hypothesis]` | …with a billboard is copied per placement, since the result depends on the placement's world transform. [hypothesis] the DS sorts the affected translucent quads by their on-screen depth per frame;… | a DS capture of overlapping billboards at different depths |
| [g3d.md:188](g3d.md) | `[hypothesis]` | …a sliver or nothing from most sides before, the same shape from every one of six yaws after. [hypothesis]: the orb and the swirl are the benevolessence the user saw (`22159` is given in `21595`, `1330` and… | the user names the scene, or a capture of the Yggdrasil effect |
| [g3d.md:265](g3d.md) | `[unknown]` | …a quad's blend and depth come from its material (`PolygonMode`, alpha), read for maps. [unknown]: the effects' alpha ramps (the orb and the swirl fade in and out) are not compared with an original capture,… | a DS capture of the orb and swirl's fade-in/out |
| [g3d.md:267](g3d.md) | `[unknown]` | …compared with an original capture, none exists for these scenes, and neither is the size of the 21510 halo. [unknown]: what `RenderCommand_8` does with a matrix stored after it (the `0x08` effect archives… | a DS capture of the 21510 halo's size |
| [g3d.md:351](g3d.md) | `[hypothesis]` | …bits 0-1 as in `JNT0` [hypothesis], `0x300` [unknown]), then a dictionary of tracks named by material, five curves `(info, value)`: scale s, scale t, rotation, translation s, t.… | ROM check of SRT0 bits 0-1 against JNT0's semantics |
| [g3d.md:351](g3d.md) | `[unknown]` | …bits 0-1 as in `JNT0` [hypothesis], `0x300` [unknown]), then a dictionary of tracks named by material, five curves `(info, value)`: scale s, scale t, rotation, translation s, t.… | ROM check of the `0x300` header word across models |
| [g3d.md:386](g3d.md) | `[hypothesis]` | …only `c04m01gds28` (C04M05) has none [hypothesis] unused texture; | a ROM check whether any material or animation references the texture |

## [item.md](item.md) — 3 markers

| Line | Marker | What the note says | What would settle it |
|---|---|---|---|
| [item.md:56](item.md) | `[unknown]` | …Whether the original registers the empty action 252 in that table is [unknown], so using a no-action worn record may still reach the target list and spend the turn for nothing ([hypothesis], `battle.md`).… | read `__sinit_020e60f8`'s action table (`battle.md` line 1346) |
| [item.md:58](item.md) | `[hypothesis]` | …so using a no-action worn record may still reach the target list and spend the turn for nothing ([hypothesis], `battle.md`).… | read `func_ov000_02171210`'s target mode for action 252 |
| [item.md:139](item.md) | `[unknown]` | …its content is observed but its purpose is [unknown]. It holds the record count (`268` at `+0x00` of the weapons' block) and one or two partitions of the name indices into group sizes that sum to the count… | read the `0x58`-byte block's purpose |

## [lighting.md](lighting.md) — 12 markers

| Line | Marker | What the note says | What would settle it |
|---|---|---|---|
| [lighting.md:57](lighting.md) | `[hypothesis]` | Its layout is reproduced as described by the USA code, without verification on the ROM. `[hypothesis]`: field 6 is read then discarded, as in the USA code. | ROM check: EU records' field 6 values against the USA handler |
| [lighting.md:64](lighting.md) | `[hypothesis]` | …the edge color marks the entry as filled. `[hypothesis]` (reported by peer `LightingFogRender`, not verified in the sources read): `unk_70` = brightness, `unk_54` = contrast.… | read `LightingFogRender`'s use of `unk_70`/`unk_54` in the USA sources |
| [lighting.md:64](lighting.md) | `[unknown]` | …`LightingInfo.cpp` (`0x68`, lines 101-102), `LightingManager.cpp` (lerp of the two arrays, l. 216-233). `[unknown]`: role of `positions`. | read the fog record's `positions` field's consumer |
| [lighting.md:88](lighting.md) | `[unknown]` | …- The `0xCF7F` mask (disable) also clears bits 12–13 ([unknown], no known effect). | check the hardware reference for the bits `0xCF7F` also clears |
| [lighting.md:97](lighting.md) | `[hypothesis]` | …`0x7FFF` at `+0x5C`, alpha `15` at `+0x60`, `densityTable[i] = 2i` (32 bytes) at `+0x64`. These offsets are [hypothesis]: they come from the value, not from a structure type. | read the structure type in the USA source or Ghidra |
| [lighting.md:111](lighting.md) | `[unknown]` | …The game overlays them in a union `[unknown]`: the parser does not reproduce the aliasing. | read the union in the USA source or across the ROM's records |
| [lighting.md:134](lighting.md) | `[hypothesis]` | …the EU indexing was not re-read instruction by instruction [hypothesis], but the values are those of the Time-Of-Day wiki page. | re-read `0x020f33bc`'s table indexing (EU) instruction by instruction |
| [lighting.md:139](lighting.md) | `[unknown]` | …`func_02046b24` values 3, 4, 10 and 0x16 [unknown]: the code is not named).… | name `func_02046b24` and its mode values 3, 4, 10 and `0x16` |
| [lighting.md:154](lighting.md) | `[unknown]` | …`0` = unused): if non-zero it indexes all tables instead of the phase. [unknown]: never observed non-zero (USA `LightingManager.h`);… | a scene state where `LightingManager+0x90` is non-zero |
| [lighting.md:195](lighting.md) | `[hypothesis]` | …applies `scale_channels` to the background and the horizon), the duration is counted as `2 × value` ticks [hypothesis]. Check: on `21520`, `SceneLight::scale` goes from 1.0 to 0.6 over 80 ticks then back… | a capture of the `21520` fade's duration in frames |
| [lighting.md:206](lighting.md) | `[hypothesis]` | …only the background follows it [hypothesis]. | a capture of a basic map's model tint during a light-scale fade |
| [lighting.md:264](lighting.md) | `[unknown]` | …Which id each of our characters and map parts carries was not compared with those polygons [unknown]. | compare the polygons' ids with the port's, and a capture with the depth pass |

## [map-archive.md](map-archive.md) — 15 markers

| Line | Marker | What the note says | What would settle it |
|---|---|---|---|
| [map-archive.md:66](map-archive.md) | `[unknown]` | `+0x26` (16 B) \| `.dat`, type `0x68` \| a code (`C01`, `T00` on 150 battle backdrops) [unknown] | ROM check of the 16-byte codes across maps; identify `C01`/`T00` |
| [map-archive.md:67](map-archive.md) | `[unknown]` | `+0x36` \| `.dat`, type `0x65`; default 0x7fff \| [unknown] | ROM check and the reader of the type `0x65` field |
| [map-archive.md:68](map-archive.md) | `[unknown]` | …default 10 \| 21 on almost every map [unknown] | ROM check and the reader of the type `0x66` field |
| [map-archive.md:69](map-archive.md) | `[hypothesis]` | `+0x40` \| list, value 13 × 4096 reduced to `[0, 2π]` \| [hypothesis] orientation on the world map | a DS capture of the camera yaw against `maplist9` value 13 |
| [map-archive.md:70](map-archive.md) | `[hypothesis]` | `+0x44`, `+0x48` \| list, values 14 and 15 (`fx32`) \| [hypothesis] position on the world map | a DS capture of the world-map position against values 14/15 |
| [map-archive.md:111](map-archive.md) | `[unknown]` | …see below), `0x7b`/`0x7c` rotated rectangles, `0x7d`/`0x7e` grid of the grotto `.bpos`. Remaining shapes [unknown]. | read the remaining region-type shapes' consumers |
| [map-archive.md:141](map-archive.md) | `[unknown]` | 9, 10 \| −1, 0 or 1 [unknown] \| `+0x64`, `+0x68` | ROM check of the values across the 978 warps and their reader |
| [map-archive.md:144](map-archive.md) | `[unknown]` | 15 \| entrance (−1 for 786 of 978, 0 to 4) [unknown] \| `+0x6c` | ROM check of the entrance values, or a capture of a value 0–4 |
| [map-archive.md:145](map-archive.md) | `[unknown]` | 16–24 \| three vectors, copies of the arrival on almost every door [unknown] \| `+0x2c`, `+0x38`, `+0x44` | ROM check and the reader of `+0x2c`/`+0x38`/`+0x44` |
| [map-archive.md:166](map-archive.md) | `[unknown]` | …value 0 class (`+0x2c`), 1 number (`+0x2d`), 2 flags (12 bits, `+0x2e >> 4`), 3 low nibble of `+0x2e` [unknown]; with flag `0x8`, 4 destination (`+0x30`), 5 and 6 (−1) [unknown], 7–9 arrival position… | ROM check of the low nibble; the type-2 reader |
| [map-archive.md:167](map-archive.md) | `[unknown]` | …with flag `0x8`, 4 destination (`+0x30`), 5 and 6 (−1) [unknown], 7–9 arrival position (`+0x38`), 10 orientation (`+0x68`), 11 (`+0x6a`), 12–20 three vectors [unknown], and with `0x20` a float (`+0x6c`).… | ROM check of the type-2 doorway values |
| [map-archive.md:168](map-archive.md) | `[unknown]` | …[unknown], 7–9 arrival position (`+0x38`), 10 orientation (`+0x68`), 11 (`+0x6a`), 12–20 three vectors [unknown], and with `0x20` a float (`+0x6c`).… | ROM check of the type-2 doorway values |
| [map-archive.md:246](map-archive.md) | `[hypothesis]` | …no automatic walk. [hypothesis] the frame-104 delay and the 140 start are I/O, not logic;… | a trace of `Field_EnterMap` state 9 and the brightness ramp |
| [map-archive.md:299](map-archive.md) | `[unknown]` | …not model is missing. Type-1 zones do not provide it (no reader, above) and the warp is type 0 (no task 8). [unknown]: the mechanism that brings the party onto the terrace (candidates: movement of a… | a melonDS capture of the terrace arrival |
| [map-archive.md:475](map-archive.md) | `[unknown]` | …An overlay object (`func_0x0218b5b0()+0x3718`) can replace the time used [unknown]. | read `func_0x0218b5b0()+0x3718`'s use |

## [maplist.md](maplist.md) — 5 markers

| Line | Marker | What the note says | What would settle it |
|---|---|---|---|
| [maplist.md:32](maplist.md) | `[unknown]` | `+4` bit 0 \| 21 \| [unknown] (4 maps); bits 1-7 uninitialised | ROM check: the four maps with `+4` bit 0 set, compared by property (town/dungeon) |
| [maplist.md:35](maplist.md) | `[unknown]` | `+0xc` bit 4 \| 9 \| copied to `func_0208a9b4()+0x9c` by `Zone3D::SwitchZone` [unknown] | read the consumer of `func_0208a9b4()+0x9c` in `Zone3D::SwitchZone`'s path |
| [maplist.md:38](maplist.md) | `[unknown]` | `+0xd` bit 7 \| 16 \| [unknown] | ROM check of `+0xd` bit 7 over all 930 maps, against the code that reads it |
| [maplist.md:41](maplist.md) | `[unknown]` | `+0xe` bits 6, 7 \| 19, 20 \| [unknown] | ROM check of `+0xe` bits 6-7 over all maps; the map-load reader |
| [maplist.md:55](maplist.md) | `[hypothesis]` | …When it is 0, `Zone3D::SwitchZone` (`0x0201384c`) copies the map id into the protagonist object (`+0x566`): [hypothesis] the last terrain region visited. | a DS capture of the protagonist object's `+0x566` after two map changes |

## [melonds-state.md](melonds-state.md) — 1 markers

| Line | Marker | What the note says | What would settle it |
|---|---|---|---|
| [melonds-state.md:570](melonds-state.md) | `[unknown]` | …the low return (y = 1) is not yet obtained in the original and remains [unknown], not to be inferred from a mere X/Z. | a capture of the `X01M05` low return (y = 1) path |

## [minimap.md](minimap.md) — 10 markers

| Line | Marker | What the note says | What would settle it |
|---|---|---|---|
| [minimap.md:37](minimap.md) | `[unknown]` | …Only the `.bmmp`/`.obg` are read here; the `z` sets and `pd_ab_*` are [unknown]. | decode `z01`–`z05` and `pd_ab_*` members and find their reader |
| [minimap.md:93](minimap.md) | `[hypothesis]` | …follow neither the name's prefix nor the size, so the byte is padding the converter left, [hypothesis]; the port keeps it as stored. | the geometry converter's code, or a byte-3 reader outside the map-screen scan |
| [minimap.md:126](minimap.md) | `[unknown]` | `0x65`, `0x67`, `0x68` \| 283 / 283 each \| 1, 1, and four 0s \| [unknown] | ROM check of the 283 records and the draw code's reader |
| [minimap.md:127](minimap.md) | `[unknown]` | `0x6d` \| 78 / 78 \| one integer \| [unknown] | ROM check of the 78 records and the reader |
| [minimap.md:128](minimap.md) | `[unknown]` | `0x6e`, `0x6f` \| 1 / 1 each (`D01M01`) \| `(0, "D01M0101_MG", 1)` and `0, 0, 104, 53, 130, 62` \| [unknown] | read `D01M01`'s consumer of `0x6e`/`0x6f` |
| [minimap.md:186](minimap.md) | `[unknown]` | …Their role (another screen, or dead art) stays [unknown]. | find a module naming `marker0`–`marker4`, or a DS capture of another screen using them |
| [minimap.md:337](minimap.md) | `[unknown]` | …their role, and `obj_mappoint.pac`'s, stay [unknown] — no module names either string. | same: no module names `marker0`–`marker4` or `obj_mappoint.pac` |
| [minimap.md:349](minimap.md) | `[hypothesis]` | …The field's area plans taking loader 0 remains the [hypothesis] it was (`re/bottom-screen.md` § 2.1). | a capture of the field's bottom screen showing loader 0 |
| [minimap.md:484](minimap.md) | `[unknown]` | What a cell's own `u16` attribute means stays [unknown] (5, 23, 3, 9 and 6 occur here);… | ROM check of the 28 cells' attributes against their drawn art |
| [minimap.md:513](minimap.md) | `[unknown]` | count. - [unknown]: `0x65`/`0x67`/`0x68`/`0x6d`, `0x6e`/`0x6f` on `D01M01`, `0x66`'s first value, `CEBK`'s `unknown_0x10` and a cell's attribute, the `z` sets and `pd_ab_*`,… | the individual field checks listed in the same line |

## [mortal-veil.md](mortal-veil.md) — 8 markers

| Line | Marker | What the note says | What would settle it |
|---|---|---|---|
| [mortal-veil.md:46](mortal-veil.md) | `[hypothesis]` | …`+0x9e` is 0 (add) without a fifth argument of 238 and nothing writes it between a script and the field [hypothesis]. The result (brown hair → lavender, orange tunic → pink) matches the user's word, but it… | a DS capture of the field after `<97(n)>` (brown hair and tunic colours) |
| [mortal-veil.md:73](mortal-veil.md) | `[unknown]` | …It is the story's "invisible to the mortals" state; how the villagers react to it is not in this note ([unknown]: not read; their talk rules use no `0x97`). | a DS capture of NPC dialogue in the invisible form |
| [mortal-veil.md:119](mortal-veil.md) | `[hypothesis]` | …hero model's own ring (outfit item 12805 of `HeroLook::new_game`, drawn always, also outside the form) is a [hypothesis] of `hero.rs`: `docs/re/party.md` reads no headgear on the party's leader.… | a real new-game save or DS capture of the hero's head slot |
| [mortal-veil.md:121](mortal-veil.md) | `[unknown]` | …whether the original draws a ring outside the form is [unknown]. | a DS capture of the hero's ring outside the form |
| [mortal-veil.md:150](mortal-veil.md) | `[unknown]` | …Whether the object's own animation advances each field frame in the original (so that the wings flap) is [unknown]: the port loops it. | a RAM read of the wings object's animation frame over consecutive field frames |
| [mortal-veil.md:158](mortal-veil.md) | `[hypothesis]` | …The model's own scale and offset inside the attachment are the identity [hypothesis]: the draw code was not followed into `GetModelBonePositionAndDirection Matrices`' use of the object's scale (`+0x5c`). | follow `GetModelBonePositionAndDirectionMatrices`' use of the object's scale `+0x5c` |
| [mortal-veil.md:173](mortal-veil.md) | `[unknown]` | …frame 3, `dq9re model` of `s023n2.chr` with `run.nsbca` / `stand.nsbca`, evidence `wing-extents.txt`). So [unknown] whether the original draws (narrow) wings on the hero outside rooms 1100..=1110 /… | a DS capture of the Observatory arrival and the first field after a new game |
| [mortal-veil.md:180](mortal-veil.md) | `[unknown]` | …Entry `0x15` is skipped by `0218fd34` and by the restore `0218f80c`; what it is [unknown] (`0218eafc` draws it between the scaled `+0x14` object and the `+0x1b` one).… | read `0218eafc`'s draw of entry `0x15` between `+0x14` and `+0x1b` |

## [movement.md](movement.md) — 9 markers

| Line | Marker | What the note says | What would settle it |
|---|---|---|---|
| [movement.md:64](movement.md) | `[hypothesis]` | [hypothesis] `Field::step` (hence `step_doorways`) also runs once per update, like `Field_CheckRegions`: the door approach counter, at `APPROACH_FRAMES = 3`, then fires… | the continuous melonDS measurement of `Field::step`'s four calls (8 VBlanks) |
| [movement.md:76](movement.md) | `[hypothesis]` | [hypothesis] scaling discrepancies (`0x28` ground hysteresis, half-pass rounding) | the same continuous measurement (`0x28` hysteresis, half-pass rounding) |
| [movement.md:110](movement.md) | `[hypothesis]` | …now maps any movement to `run` and only a hero that does not move to `stand` (the previous threshold was a [hypothesis] of `characters.md`, now refuted).… | none: the note records the old threshold as already refuted |
| [movement.md:114](movement.md) | `[hypothesis]` | …Passing `Hero::is_walking()` to the gait would model both [hypothesis], it needs the application call sites (`app.rs`, `native.rs`). | pass `Hero::is_walking()` to the gait in `app.rs`/`native.rs` and test the wall-press and decay cases |
| [movement.md:134](movement.md) | `[hypothesis]` | …The box is not rotated with the piece (as in the game): [hypothesis] floor pieces have no angle. | ROM check: any floor-collision piece with a nonzero attribute angle |
| [movement.md:265](movement.md) | `[unknown]` | …a cutscene is not played with the queue. `[unknown]`: which scripts set it (the setters are `0x020398b4`/`0x0203983c`, called from `ov_017`). | trace `0x020398b4`/`0x0203983c`'s callers in `ov_017` |
| [movement.md:271](movement.md) | `[hypothesis]` | …the rule only runs on the field. `[hypothesis]` (its argument, `GameResources+0x36fc`, is not named). | name `GameResources+0x36fc` and read `func_02046b08` |
| [movement.md:303](movement.md) | `[unknown]` | …it is not the hero on foot ([unknown]: vehicle?). | a DS state where `GameState+0x32c` is non-null |
| [movement.md:352](movement.md) | `[hypothesis]` | …evaluates `sin`/`cos` in `f64` on the argument `0x6487 − angle` (one less than a full turn, like the game): [hypothesis] bit-identical, possible one-unit discrepancy on rotated pieces. | a rotated-piece capture or a fixed-point comparison against `0x020c3260` |

## [nitro-sdk.md](nitro-sdk.md) — 13 markers

| Line | Marker | What the note says | What would settle it |
|---|---|---|---|
| [nitro-sdk.md:122](nitro-sdk.md) | `[hypothesis]` | Probable SDK canonical names are [hypothesis]: the routines are not identified by reference to the source, only by their observed behaviour. | reference the SDK source for the canonical names |
| [nitro-sdk.md:134](nitro-sdk.md) | `[hypothesis]` | …GBATEK bits marked `[hypothesis]` are not verified point by point in this batch;… | none: the line states the notation; each flagged bit is its own row |
| [nitro-sdk.md:135](nitro-sdk.md) | `[unknown]` | …GBATEK bits marked `[hypothesis]` are not verified point by point in this batch; `[unknown]` flags an unresolved bit. | none: the line states the notation |
| [nitro-sdk.md:144](nitro-sdk.md) | `[hypothesis]` | …protection unit enable `[hypothesis]` \| yes, no `bl`, returns `bx lr` | check bit 0 of the CP15 control register (GBATEK / ARM ARM) |
| [nitro-sdk.md:145](nitro-sdk.md) | `[hypothesis]` | …`0x10` \| `func_020c8a08` \| `Cp15_DisableProtectionUnit` \| control register, `bic #1` \| bit 0 cleared `[hypothesis]` \| yes, no `bl`, returns `bx lr` | same: CP15 control register bit 0 |
| [nitro-sdk.md:157](nitro-sdk.md) | `[unknown]` | …argument layout not traced `[unknown]` \| yes, no `bl`, `pop {r4,pc}` | trace `0x0208c9dc`'s arguments from its callers |
| [nitro-sdk.md:159](nitro-sdk.md) | `[unknown]` | …LYC bits 8–15, bit 7 from r0 bit 8 \| VCount compare line; bit 7 `[unknown]` \| yes, no `bl`, returns `bx lr` | check GBATEK's DISPSTAT bit 7 |
| [nitro-sdk.md:160](nitro-sdk.md) | `[hypothesis]` | …`func_020c3864` \| `Disp_SetDispstatVBlankIrq` \| `0x04000004` bit 3 (`orr`/`bic #8`) \| VBlank IRQ enable `[hypothesis]` \| yes, no `bl`, returns `bx lr` | GBATEK's DISPSTAT bit 3 |
| [nitro-sdk.md:162](nitro-sdk.md) | `[hypothesis]` | …`0x04000350` (CLEAR_COLOR), `0x04000354` (CLEAR_DEPTH) \| 3D clear colour and depth; bit 15 = fog flag `[hypothesis]` \| yes, no `bl`, returns `bx lr` | GBATEK's CLEAR_COLOR bit 15 |
| [nitro-sdk.md:163](nitro-sdk.md) | `[hypothesis]` | …otherwise matrix stack level, bits 8–12 `[hypothesis]` \| yes, no `bl`, returns `bx lr` | GBATEK's GXSTAT bits 8–12 |
| [nitro-sdk.md:164](nitro-sdk.md) | `[unknown]` | …`0x30` \| `func_020c5680` \| `G3_GetGxstatBit13` \| reads `0x04000600` \| -1 if bit 14; otherwise bit 13 `[unknown]` \| yes, no `bl`, returns `bx lr` | GBATEK's GXSTAT bit 13 |
| [nitro-sdk.md:165](nitro-sdk.md) | `[hypothesis]` | …otherwise bit 1 (box test result `[hypothesis]`) \| yes, no `bl`, returns `bx lr` | GBATEK's GXSTAT bit 1 |
| [nitro-sdk.md:166](nitro-sdk.md) | `[unknown]` | …reads `0x04000304` bit 0 (`tst #1`, `movne #1`) \| returns 1 if POWCNT1 bit 0 is 1; hardware role `[unknown]` \| yes, no `bl`, returns `bx lr` | GBATEK's POWCNT1 bit 0 |

## [party.md](party.md) — 6 markers

| Line | Marker | What the note says | What would settle it |
|---|---|---|---|
| [party.md:208](party.md) | `[hypothesis]` | …the armour 13007's defence is 2. [hypothesis]: the attack and defence fields as named come from the wiki and the item descriptions, not from a battle state;… | a battle state or damage computation using the named fields; the rate fields in `func_02084ef8` |
| [party.md:251](party.md) | `[hypothesis]` | …`Party::award_with` adds the total whole; the multiplayer meaning of the two share fields is [hypothesis] (`docs/re/battle.md` § "The order the reward anchors impose"). | a multiplayer or battle oracle whose share is not the whole total |
| [party.md:292](party.md) | `[unknown]` | …Whether the game enforces 152 is [unknown]; the file only states it. | a capture filling more than 152 bag slots, or the bag code's bound |
| [party.md:310](party.md) | `[hypothesis]` | name \| empty [hypothesis] \| the name is typed on the creation screen (`ov_009` step 8);… | a DS creation save with a typed name, or the creation screen's stored name |
| [party.md:315](party.md) | `[hypothesis]` | …`dq9_formats::hero::HeroLook::new_game` still says item 12805 (the halo) there; that is a [hypothesis] of `hero.rs`, not of the record — the record is the evidence used here. | a real new-game save's head slot (`pro1.ml1` has `0xffff`), then fix `hero.rs` |
| [party.md:437](party.md) | `[unknown]` | …experience). The wiki's reading of the call site as "turns spent alive" is refuted by the missing HP test. [unknown]: what bit 0 of `live + 0xA8` is. | decompile the reward loop's test of `live+0xA8` bit 0 |

## [rom-layout.md](rom-layout.md) — 7 markers

| Line | Marker | What the note says | What would settle it |
|---|---|---|---|
| [rom-layout.md:5](rom-layout.md) | `[hypothesis]` | …Every line can be checked with the tool; hypotheses are marked [hypothesis]. | none: the line states the note's notation, not an open question |
| [rom-layout.md:17](rom-layout.md) | `[hypothesis]` | ARM7 \| `0x02380000`, 0x28FC4 bytes (uncompressed, probably the standard SDK ARM7 binary [hypothesis]) | compare the ARM7 blob with the published SDK binary or check its imports |
| [rom-layout.md:34](rom-layout.md) | `[hypothesis]` | Overlays 7, 18 and 22 contain only 0x20 bytes (one static initializer table entry): "empty" slots [hypothesis]. Overlay 32 is also 0x20 bytes but reserves 0xA2000 bytes of .bss at `0x02200180` (buffer/heap… | read each of overlays 7, 18 and 22's initializer-table entries |
| [rom-layout.md:35](rom-layout.md) | `[hypothesis]` | …Overlay 32 is also 0x20 bytes but reserves 0xA2000 bytes of .bss at `0x02200180` (buffer/heap [hypothesis]). | read overlay 32's code for the `0x02200180` region |
| [rom-layout.md:113](rom-layout.md) | `[unknown]` | stb \| 46 \| 1.4 M \| `SB2.` \| [unknown] | decode the `SB2.` containers (`stb.md`) or find their reader |
| [rom-layout.md:115](rom-layout.md) | `[unknown]` | nat \| 10 \| 245 K \| — \| [unknown] | identify the `nat` files' reader in the code |
| [rom-layout.md:117](rom-layout.md) | `[unknown]` | lia \| 8 \| 14 K \| `LI5.` \| [unknown] | decode the `LI5.` files and find their reader |

## [save.md](save.md) — 20 markers

| Line | Marker | What the note says | What would settle it |
|---|---|---|---|
| [save.md:140](save.md) | `[unknown]` | +0x10, +0x12 \| u16 \| two fields of `g_Zone3D` (`0x0201bc88`, `0x0201bc7c`) \| [unknown] | read the writers of `0x0201bc88`/`0x0201bc7c` |
| [save.md:141](save.md) | `[unknown]` | +0x14 \| u8 \| bit 3 of a zone flag \| [unknown] | read the zone-flag byte whose bit 3 is stored |
| [save.md:142](save.md) | `[unknown]` | +0x15 \| u8 \| `GameState+0x7e7e` \| [unknown] | read the writer and reader of `GameState+0x7e7e` |
| [save.md:143](save.md) | `[unknown]` | +0x16, +0x18, +0x1a \| u16 \| `GameState+0x7e78..0x7e7c` \| [unknown] | read the writer and reader of `GameState+0x7e78..0x7e7c` |
| [save.md:207](save.md) | `[unknown]` | …bit 2 and `+0x15` plus the three words `+0x16`, `+0x18`, `+0x1a` from `func_0203e524` (their meanings stay [unknown], as on the read side); | read `func_0203e524`'s outputs |
| [save.md:251](save.md) | `[unknown]` | …the function that consumes the code and builds the menu is not in the decompilation corpus ([unknown]), but melonDS shows what the menu does with both flags: on a container holding a valid slot 0 *and* a… | the title-menu builder (as `title.md` line 36) |
| [save.md:307](save.md) | `[hypothesis]` | its reader in the port does not read that block, but the DS `Save_UnpackSuspend` would. [hypothesis] — a separate, still-open case — the DS also accepts that seeded slot 0 (a normal log written from a… | drive a suspend-only container, then boot with a seeded normal slot 0 |
| [save.md:387](save.md) | `[hypothesis]` | …quick save's live pose (`6d00002a…`, map 109, angle 10752) is overwritten by slot 0's `214ef757…`. Cause: [hypothesis] the load writes a normal save of the slot-0 log the title read at boot — the only… | trace the “Creating backup.” caller, or a DS drive of the backup write |
| [save.md:402](save.md) | `[unknown]` | …A slot 0 whose header says `Valid` but whose block checksum is stale is [unknown] on the console (never driven): the port's `current_slot` requires the three checksums, so it takes the clear branch there.… | a DS drive with a stale block checksum |
| [save.md:462](save.md) | `[unknown]` | `+1` bits 0-3 \| `+0x56a` \| [unknown] | read the writer and reader of the `+0x56a` mapping |
| [save.md:463](save.md) | `[unknown]` | `+1` bit 4 \| `+0x78` bit 30 \| [unknown] | read the writer and reader of the `+0x78` bit 30 mapping |
| [save.md:464](save.md) | `[unknown]` | `+1` bits 5-7, `+0x13f` bits 0-2 \| `+0x56b` bits 0-2, 4-6 \| [unknown] | read the writer and reader of the `+0x56b` mapping |
| [save.md:468](save.md) | `[unknown]` | …(u32), `+0x54` (u16) \| `+0x950`, `+0x954` \| current vocation (used to load the vocation file, `0x02082fd4`); [unknown] | read the vocation word's second field |
| [save.md:472](save.md) | `[hypothesis]` | `+0x111` (9) \| `+0x910` \| masteries [hypothesis]; not typed | read `+0x111` (9 bytes) as masteries and the skills panel's reader |
| [save.md:474](save.md) | `[unknown]` | `+0x13e` bits 0-2 \| `+0x18` bits 0-2 (set, never cleared) \| [unknown] | read the writer and reader of `+0x18` bits 0-2 |
| [save.md:475](save.md) | `[unknown]` | `+0x13f` bits 3-7 \| `+0x94c` \| [unknown] (5 in the demo) | read the writer of `+0x94c` (5 in the demo) |
| [save.md:479](save.md) | `[unknown]` | `+0x17c` (0xc0) \| `+0x4a4` \| [unknown] | read the writer and reader of `+0x4a4` |
| [save.md:490](save.md) | `[hypothesis]` | …of the event block (indices 1,952 to 2,591, 80 bytes) reset to zero in the game (the demo had 211 set). [hypothesis] temporary zone flags, cleared on map load. | a capture of the flags across a map load |
| [save.md:509](save.md) | `[unknown]` | `0x2c0` \| 0xc \| [unknown] | read the block at `0x2c0` |
| [save.md:795](save.md) | `[hypothesis]` | …copied to `g_Zone3D+0x2774`, it is not the hero's position on resume (§ "Position on resume"). [hypothesis] return point on the overworld map (id `11492` is 20002 = `F02` in the demo, the vector (−57;… | a capture of the overworld return point |

## [sdat.md](sdat.md) — 9 markers

| Line | Marker | What the note says | What would settle it |
|---|---|---|---|
| [sdat.md:133](sdat.md) | `[hypothesis]` | …The exact equivalence of our gains with the hardware mix (channel volume dividers) is [hypothesis]. | a DS or emulator capture of the hardware mix's channel volume dividers |
| [sdat.md:141](sdat.md) | `[unknown]` | …`+0x2788` of the zone object is 0 and its halfword `+0x2786` is 1900, the id becomes 1900: not modeled [unknown] (what these fields are is not read). | read the writer of the zone fields `+0x2786`/`+0x2788` |
| [sdat.md:148](sdat.md) | `[unknown]` | …14 (field regions) becomes 16 under a global condition (`0x0202ae28`/`0x0202b7e8`, unidentified object) [unknown]: `dq9-formats` keeps 14. | identify the object read by `0x0202ae28`/`0x0202b7e8` |
| [sdat.md:210](sdat.md) | `[hypothesis]` | …a looping wave is released at the end of the tracks [hypothesis]. On the ROM the 54 effects of archive 100 sound and end on their own in under 20 s (test `field_effects_sound_and_end`), the measured ones… | a sequence capture of a held looping wave, against the SDK's release semantics |
| [sdat.md:230](sdat.md) | `[hypothesis]` | …duration)` \| volume of the music and of players 5 to 7 (`Bgm_SetVolume` `0x0209c2f0`), duration in frames [hypothesis] \| `Sound::BgmVolume`, linear fade | a capture of `Bgm_SetVolume`'s fade over its duration |
| [sdat.md:263](sdat.md) | `[hypothesis]` | 101 \| `<ST=…>` (`0xFF1C`) with a valid choice [hypothesis] \| `MsgWin_Update`, not wired | a script using `<ST=…>` and the message code's dispatch |
| [sdat.md:286](sdat.md) | `[unknown]` | …Neither the format of this list nor each character's archive is read [unknown]: footsteps are not reproduced. | decode the animation sound list; a capture of footsteps |
| [sdat.md:321](sdat.md) | `[hypothesis]` | …the SDK semantics for a length of 0 have not been re-read in its code [hypothesis]. | read the SDK driver's length-0 handling |
| [sdat.md:332](sdat.md) | `[hypothesis]` | …the SDK's exact formula in driver steps is not verified [hypothesis]. | read the SDK driver's sweep and portamento formula |

## [stb-natives.md](stb-natives.md) — 26 markers

| Line | Marker | What the note says | What would settle it |
|---|---|---|---|
| [stb-natives.md:80](stb-natives.md) | `[hypothesis]` | …That `currentNumTicks_` (`+0x3c8`) counts VBlanks is a [hypothesis], consistent with these values. | read the reader/writer of `+0x3c8` in the window code |
| [stb-natives.md:123](stb-natives.md) | `[hypothesis]` | …wiki: selection of the "voice" sound [hypothesis] | find the reader of `W+0x99c` in `020439c0`/`0204501c` |
| [stb-natives.md:124](stb-natives.md) | `[hypothesis]` | …stopping the message counter during the caption is not modelled [hypothesis] | a capture of a caption's message counter, and its code path |
| [stb-natives.md:129](stb-natives.md) | `[hypothesis]` | …Bit 0 of `+0x98` instead cuts sprite drawing (`0203dda4`, `0203ddf0`) \| [hypothesis]: `0208f88c` draws the NPCs' shadow;… | identify `0208f88c`'s shadow draw; a capture of an NPC shadow |
| [stb-natives.md:131](stb-natives.md) | `[hypothesis]` | …eye and target of the field camera relative to the hero, as at the start of the event [hypothesis] \| the game recomputes the pose from its camera state, which we do not port | a capture of the camera pose after native 328 |
| [stb-natives.md:132](stb-natives.md) | `[hypothesis]` | …objects of the hero's winged form (wings, halo) [hypothesis]. Called with `1` everywhere in the data, at the end of a cutscene \| these objects are not drawn (the hero has neither wings nor halo): `809(1)`… | read `0x0218fcf8`'s object selection, or a capture |
| [stb-natives.md:178](stb-natives.md) | `[hypothesis]` | …554 and 712 are sounds, played by `audio.rs`), 581/582 (NPC shadows [hypothesis], not drawn), 809 (objects of the hero's winged form [hypothesis], not drawn), and motions whose name no package of the model… | identify `0208f88c`'s shadow draw; a capture of an NPC shadow |
| [stb-natives.md:179](stb-natives.md) | `[hypothesis]` | …by `audio.rs`), 581/582 (NPC shadows [hypothesis], not drawn), 809 (objects of the hero's winged form [hypothesis], not drawn), and motions whose name no package of the model has:… | a capture of the winged form's 809 objects |
| [stb-natives.md:238](stb-natives.md) | `[hypothesis]` | …The level at the start (1) is [hypothesis] (what `102` leaves).… | a capture of the cover level at native 103's start |
| [stb-natives.md:240](stb-natives.md) | `[hypothesis]` | …Physical screen: see 109/110; [hypothesis] main is the top screen by default (wiki).… | a capture of the main engine's screen, and the code's choice |
| [stb-natives.md:264](stb-natives.md) | `[hypothesis]` | …Wiki (`Engine-Functions.md` l.40, 49; `Event-Scripts.md` l.153): "places a character", [hypothesis] EU, not verified.… | read the EU handler's placement rule, or a capture |
| [stb-natives.md:266](stb-natives.md) | `[hypothesis]` | …consistent with 544 in radians, [hypothesis] EU. On the USA side, `Object3D` (`World/Object3D.h` l.110–113) carries `rotation_` with no proven link to this native.… | read the EU handler's angle unit |
| [stb-natives.md:268](stb-natives.md) | `[hypothesis]` | …the bits above (`0x01` stop without looping) differ from the wiki (`Event-Scripts.md` l.181, EU, [hypothesis]) which speaks of "bit 1" = play once.… | read native 210's bit test on the EU ROM |
| [stb-natives.md:273](stb-natives.md) | `[unknown]` | …it is the length → duration divisor ("speed"), duration unit [unknown]. | read `021579ac`'s duration computation |
| [stb-natives.md:275](stb-natives.md) | `[hypothesis]` | …Curve passing through the points; spline type [hypothesis] (Catmull-Rom, wiki).… | read the path interpolation code's spline |
| [stb-natives.md:291](stb-natives.md) | `[unknown]` | …Whether such an archive also replaces the model is [unknown]. | read native 229's model replacement, or a capture |
| [stb-natives.md:328](stb-natives.md) | `[unknown]` | …Role of `p` in `0204501c` [unknown]. No string call in the scripts.… | read `0204501c`'s use of `p` |
| [stb-natives.md:336](stb-natives.md) | `[unknown]` | …it also clears `W+0x40` and sets `W+0x19cd`, whose consumer is still [unknown]. The offsets apply to the window rect (`02043b6c`): frame and text move together, four phases, and the script's 30 ticks run… | find the reader of `W+0x19cd` |
| [stb-natives.md:351](stb-natives.md) | `[unknown]` | …Identity of the subsystems per bit [unknown] (0x8 and 0x400: see 536/568).… | read the `SetFlags04` mask consumers (`0x2000`, `0x40`, `2`) |
| [stb-natives.md:355](stb-natives.md) | `[unknown]` | …degrees (same `0x47/4096` conversion as 327). [unknown]: half-angle or full field (the Nitro SDK expects the sine/cosine of the vertical half-angle;… | read `0202e9b4`'s use of the angle, or a capture of the FOV |
| [stb-natives.md:359](stb-natives.md) | `[unknown]` | …The two marks (bit 9, bit `0x40`) are not modelled [unknown]. | read the reader of the doorway record's bits 9 and `0x40` |
| [stb-natives.md:379](stb-natives.md) | `[hypothesis]` | …no rendered effect [hypothesis]. `02160938`; , `q2:212–299` | a capture of the weapon change on a hero whose weapon is drawn |
| [stb-natives.md:387](stb-natives.md) | `[unknown]` | …Fine semantics of the other modes [unknown]. `02160da8` | read `02160da8`'s other modes |
| [stb-natives.md:389](stb-natives.md) | `[unknown]` | …Gameplay meaning of the subsystems of 0x2 and 0x8 [unknown]. `02161374` | read `02161374`'s mask consumers |
| [stb-natives.md:392](stb-natives.md) | `[unknown]` | …Bit `0x40` of the placement object: no reader found [unknown]. `02161524`; , `q2:59–70`.… | find the reader of the placement object's `0x40` |
| [stb-natives.md:413](stb-natives.md) | `[unknown]` | …Allocator 0 is the event system's: the actual scripted index [unknown]. | read the scripted allocator index (`HMRFAllocator` table) |

## [stb.md](stb.md) — 13 markers

| Line | Marker | What the note says | What would settle it |
|---|---|---|---|
| [stb.md:132](stb.md) | `[hypothesis]` | …The wiki's readings (208 in radians, 210 "bit 1") are [hypothesis] EU. Open conflict on the bits of 210 (`0x01` versus "bit 1"). | read native 210's bit test on the EU ROM (`stb-natives.md` row) |
| [stb.md:139](stb.md) | `[unknown]` | …Always called with 570; meaning [unknown]. | read the reader of `flags_` bit 4 and of placement `0x40` |
| [stb.md:176](stb.md) | `[unknown]` | …a loop of more than one million instructions without `yield` stop the script with a `Fault`, never a panic. [unknown]: the effect of a division by zero on the DS (the `_s32_div_f` routine is not analysed);… | analyse `_s32_div_f`, or a capture of a script dividing by zero |
| [stb.md:177](stb.md) | `[hypothesis]` | …[unknown]: the effect of a division by zero on the DS (the `_s32_div_f` routine is not analysed); [hypothesis] `sin`/`cos`: the game converts to double and calls a software routine (`0200c578`, `02009424`,… | compare `0200c578`/`02009424`/`02008dcc`'s results with `f64::sin` |
| [stb.md:185](stb.md) | `[hypothesis]` | …No code sets `+0x40` outside the interpreter in what has been read: [hypothesis] it is a cutscene skip (the skip test `ov_001::02156858` moves `EventState_Run` to state 0xe and sets `+0x15c`, read by… | read native 595's use and `ov_001::02156858`'s state move |
| [stb.md:200](stb.md) | `[unknown]` | The three numbers come from the event record (values 9 to 11 of the list, 100, 200, 300 everywhere). [unknown]: the call of entry 200 has not been found (`Stb_Start` has only two callers in `ov_001`, for… | find the call of entry 200 in `ov_001` |
| [stb.md:228](stb.md) | `[hypothesis]` | …The state of a declared character (0 here) comes from its animation controller [hypothesis]. Mode 10 of 566 binds the party's guest (`characters.md`, § The guest);… | read the character's state source in the animation controller |
| [stb.md:229](stb.md) | `[unknown]` | …mode 9 (reads `E+0x116`) is not modelled [unknown]. | read mode 9's `E+0x116` consumer |
| [stb.md:319](stb.md) | `[hypothesis]` | …the parent's scale is inherited [hypothesis], which the scripts reset to 1 for the attached model.… | a capture of a bone-attached model with a parent scale other than 1 |
| [stb.md:327](stb.md) | `[hypothesis]` | …projection offset by `(−6, −76)`), slightly in front of the actor, at a scale of one texel per DS pixel [hypothesis]: the game draws it in 2D over the image. | a capture of the bubble's size at a known distance |
| [stb.md:466](stb.md) | `[hypothesis]` | [hypothesis] `D01M02`'s west stair (arrival from warp 0 of `D01M01`, at `(-7.8, 0.26, 13.35)`) | walk the west stair on the original (melonDS) to the exit |
| [stb.md:483](stb.md) | `[hypothesis]` | …objects of 809 and shadows of 581/582 [hypothesis]. | a capture of palette 238's modes 1/2 and the 809 objects / 581/582 shadows |
| [stb.md:484](stb.md) | `[hypothesis]` | …- Nature (30 Hz or 60 Hz) of `currentNumTicks_`: [hypothesis] VBlank, not demonstrated. | a RAM read of `currentNumTicks_` against VBlank counts |

## [title.md](title.md) — 4 markers

| Line | Marker | What the note says | What would settle it |
|---|---|---|---|
| [title.md:36](title.md) | `[unknown]` | The menu consumer is [unknown]. The function that reads the entry code and builds the title menu is not in the decompilation corpus.… | read the title-menu builder that consumes `ov_004::0216dad0`'s entry code (not in the corpus) |
| [title.md:40](title.md) | `[unknown]` | …The code consumer stays [unknown], but the code-0 menu is observed.… | the same unread consumer of the entry code; a DS capture of the code-0 menu is the fallback |
| [title.md:83](title.md) | `[hypothesis]` | …- The resolved UI facts stay [hypothesis]: the menu's own rows and their order are [unknown] (see above), and the title's graphics are not decoded. | a DS capture of the menu for each entry code, plus the title menu builder's disassembly |
| [title.md:84](title.md) | `[unknown]` | …the menu's own rows and their order are [unknown] (see above), and the title's graphics are not decoded. | decode the title's graphics data; the menu builder's disassembly |

## [tools.md](tools.md) — 1 markers

| Line | Marker | What the note says | What would settle it |
|---|---|---|---|
| [tools.md:442](tools.md) | `[hypothesis]` | …The cadence of `Field::step` (doors) remains [hypothesis] — 4 calls at 30 Hz = 8 VBlanks — until the melonDS measurement described in [`movement.md`](movement.md) is done.… | the melonDS measurement of `Field::step`'s four calls (8 VBlanks) |

## [trigger.md](trigger.md) — 7 markers

| Line | Marker | What the note says | What would settle it |
|---|---|---|---|
| [trigger.md:52](trigger.md) | `[hypothesis]` | [hypothesis] These are the scenario arcs the player can follow in any order: each keeps its own progress. | a DS capture switching scenario arcs; a ROM check of the scenario table's per-arc progress |
| [trigger.md:251](trigger.md) | `[hypothesis]` | …"already done today" [hypothesis] | a DS capture doing the action twice in one day, or the date comparison's code |
| [trigger.md:462](trigger.md) | `[hypothesis]` | …The loading queue is assumed empty [hypothesis] (in the game, a non-empty queue suppresses the reload).… | a capture with a pending load at the event's start, or the queue test's code |
| [trigger.md:472](trigger.md) | `[unknown]` | …rebuilds (field monsters, characters `0xc9`–`0xce`, objects loaded by `ov_017::021a28a8`) remains [unknown]; the conversation counter reset comes from `Track_Advance` (point 1), not from the rebuild. | decompile `ov_017::021a2fa0`'s remaining work (field monsters, characters `0xc9`–`0xce`, objects) |
| [trigger.md:537](trigger.md) | `[unknown]` | …- `func_0201b588()` (condition [unknown]) sets flag 1949 (`0x0201bb84`): it is not a map id, so `map_visit_flag(1949)` follows the general branch (`2729`).… | read `func_0201b588`'s condition (it sets flag 1949) |
| [trigger.md:540](trigger.md) | `[unknown]` | …Branch `0x02012f24` for maps outside `99..=9999` and `20000..=29999` remains [unknown]. | read `0x02012f24`'s branch for maps outside `99..=9999` and `20000..=29999` |
| [trigger.md:635](trigger.md) | `[unknown]` | …What `arg + 0x8005` means (task id, compared to `+0x44ae` of the game resources at the end) remains [unknown]. | read the end of `0x02064a34` comparing `arg + 0x8005` with `+0x44ae` |

