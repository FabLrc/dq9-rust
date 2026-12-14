# Event scripts (`evNNNNN.stb`, `SB2`)

Implementation: `crates/dq9-formats/src/stb.rs` (`Script::parse`, `Instr`,
`Function::native_calls`). Tool: `cargo dq9re stb data/event/ev03030.gp2 [--lang fr]`
disassembles the script and prints the message text next to the native 400 calls.
The interpreter that runs these scripts is in `dq9-core` (§ [Interpreter](#interpreter-dq9-core-j3));
their effects are played on screen by `dq9-app` (§ [On-screen execution](#on-screen-execution-dq9-corecutscene-dq9-app)).

These are the scripted cutscenes started by trigger action 0x77 (`trigger.md`):
camera, character movement, dialogue, battles.

## Files

689 scripts, one per archive: 523 in `data/event/evNNNNN.gp2`, 165 in
`data/evspt_lv5/evNNNNN.gp2`, 1 in `data/event_lv5`. Each archive contains
`evNNNNN.stb` and a per-language text table `evNNNNN_<lg>.bin` (`table.md`,
records `[message number, text]`, numbers starting at 100).

The 524 event numbers passed to action 0x77 are archives of `data/event` or
`data/evspt_lv5` (502) or entries of `data/event/eventlist6.bin` and `evl_quest.bin`
(record tables of type 102). Observed fields of these entries:
`[chapter, ?, ?, ?, room, event, archive, Japanese name, script name, 100, 200,
300, x, y, z, angle, ?, -1, ?, ?, font "font12eventA…", ?, ?]`, the archive possibly
differing from the event (1520 → `ev01515`) **["?" fields unknown]**.

## Header

32-bit words, little-endian (`ov_017::021d4c04` checks the 3 bytes `SB2`):

| Word | Content |
|---|---|
| 0 | `SB2\0` |
| 1 | function record run without an entry number (`ov_017::021d4ce4`, number < 0) |
| 2 | code base: code, jump, call and string offsets are relative to it |
| 3, 4 | table of entries `(number, record)` × count (e.g. 100, 200, 300) |
| 6 | number of script global variables (0 to 5) |
| 5, 7 | always 0 |

## Functions

A `0x38`-byte record `[code, 0, frame slots, parameters, zeros…]` is
followed by its code: `record + 0x38 == base + code` for every reached
function (check `event_scripts_decode`). The second word is reserved zero: `Stb_Call`
(`ov_017::021d4af8`), `Stb_Start` and `Stb_Return` read only `+0`, `+8` and `+0xc`, and the
word is zero in all 1,282 routine records of the 54 chapter-2 scripts
(`build/evidence/re-trigger-stb-ch2/routine-headers.txt`, `8c5b1bd609ff`).
On call (`ov_017::021d4af8`), the last `parameters` stack values become the first frame slots, the
others are zeroed. Constant strings (animation names `stand`, `walk`…,
Shift-JIS markers) are stored between functions: `Script::parse` only decodes
code reached from the entries (jumps and calls followed), like the interpreter.

## Machine (`ov_017::021d4e38`)

Three-word instructions `[op, a, b]`. Stack of 8-byte values `(type, value)`:
0 integer, 1 float, 2 string, 3 address. Arithmetic operations accept mixed integer and
float (the integer is converted), otherwise the interpreter stops with an error
(`FUN_0200159c(-1)`).

| Op | Effect |
|---|---|
| 0 | nothing |
| 1 / 2 | pushes the value / the address of variable `a` with scope `b` |
| 3 | pushes constant `b`: `a` = 1 integer, 2 float, 3 string (offset from the base) |
| 4 | pops |
| 5 | assignment: pops value and address, writes, pushes the value back |
| 6 / 7 / 8 / 9 / 0xa | `+` `−` `×` `/` `%` (0xa: integers) |
| 0xb / 0xc / 0xd | negation, integer → float, float → integer |
| 0xe | comparison `a`: 0x28 `==`, 0x29 `!=`, 0x2a `<`, 0x2b `<=`, 0x2c `>`, 0x2d `>=`; pushes 0 or 1 |
| 0xf | return with the top value; at the outermost frame, end of script (value kept at `+0x4c`) |
| 0x10 | jump to `base + a` |
| 0x11 / 0x12 | pops; jumps if false / true, pushing back 0 / 1 when `b` ≠ 0 (`&&`, `\|\|`) |
| 0x13 | call of the function whose record is at `base + b` |
| 0x14 | pops `a` values and passes them to a debug output |
| 0x15 | native call: pops `a` values, the first is the native number |
| 0x16 | nothing at run time: the interpreter's case is empty and reads neither operand (`ov_017::021d4e38`); `a` is a compiler annotation never consumed — 0/1 at a small routine's loop head/exit, 2–50 labelling the branch regions of large scenes (526 occurrences, operands 0–50, over the 54 chapter-2 scripts) **[opaque compiler label]** |
| 0x17 | suspends the script until the next frame (resumes at the next instruction) |
| 0x18 / 0x19 / 0x1a | bitwise and / or, logical not (integers) |
| 0x1b | end of script |
| 0x1c | a skipped region's terminator: increments `+0x50`, and only when the skip word `+0x40` is set clears it, advances one instruction and suspends; otherwise it falls through like 0x16. `+0x50` is zeroed by `Stb_Start` and read nowhere in the corpus; no op 0x1c occurs in the 54 chapter-2 scripts **[inert counter]** |
| 0x1d / 0x1e | sine / cosine |

Variable scopes (`b` of ops 1 and 2): 1 frame slot, 2 slot `a + popped integer`,
4 element `popped integer` of the array whose address is in slot `a`, 0x40 global;
8, 0x10, 0x20 and 0x200 are the same as 1, 2, 4 and 0x40, retyping the slot as float.
The data only use 1, 8 and 0x40.

Statistics (reached code of the 689 scripts): 393,719 constants, 80,237 native calls,
20,685 function calls, no opcode beyond 0x1e.

## Natives

Table `{function, number}` × 304 at `ov_001::02164d6c` (terminated by `{0, -1}`), numbers
0–9, 100–122, 200–240, 300–328, 400–421, 500–603, 700–738, 800–845; the functions are in
overlay 1 (`ov_001::0215ae1c…`). `ov_017::021d4bc8` calls the native with a pointer to
its arguments (without the number) and their count. A native pushes nothing: it returns its
results through address arguments (op 2).

The handler's C return value is **ignored**: `Stb_CallNative` (`ov_017::021d4bc8`) calls
the pointer then returns; case 0x15 of `Stb_Run` continues at the next instruction.
A return of 0 is therefore neither a wait nor a result on the stack. Waits are
script loops that poll an address output then execute `yield`.

Argument access (8-byte values, indices below exclude the native number):

| Function (`ov_017`) | Effect |
|---|---|
| `021d60f4` (`StbArg_Int`) | reads the value word; converts a float to integer via `0200c5fc` if type 1 |
| `021d6110` (`StbArg_Float`) | reads the value word; converts an integer to float via `0200c670` if type 0 |
| `021d612c` (`StbArg_Str`) | reads the value word (string pointer) |
| `021d6134` / `021d6148` | write the value word of the pointed slot if the argument is of type 3 (address); do not change its type |

These facts come from the decompilation and the ARM9 software conversions;
they are not a run-time observation under an emulator.

The compiler writes the number as `base + offset` (`int 400; int 5; add`):
folded, it is constant for all 80,237 calls, which use 228 natives
(`Function::native_calls`, test `event_scripts_decode`).

The [inventory of the 228 natives used](stb-natives.md) details, by family,
arguments, established effects, handler/engine addresses and identification limits.
Entries still uncertain stay numbered.

206 queues an absolute position, 208 a rotation (radians), 210 a named
animation; they are not three movement variants. STB actors, their
bindings and the characters/models belong to three distinct spaces.
Commands are queued per channel; 224 waits for the current animation to end,
unlike 210. Duration units: `stb-natives.md`, § Time and units (fade in 60 Hz
ticks, movements in tick pairs, i.e. 30 Hz nominal).

Summary of the five most frequent natives (EU ROM, cloned USA source, wiki):

- **206, 208, 210**: EU handlers located (`ov_001`, `0215bfd4`, `0215c138`, `0215c298`,
  names in `re/symbols.txt`). Absent from the cloned USA decompilation (it contains neither
  the native table nor the SB2 VM); roles established from the EU ROM (queue commands, `stb-natives.md`).
  The wiki's readings (208 in radians, 210 "bit 1") are **[hypothesis] EU**. Open conflict
  on the bits of 210 (`0x01` versus "bit 1").
- **570**: established. `570(slot, b)` hides (`b=0`) or shows (`b≠0`) the object bound to the slot:
  the handler sets mask `1` of `Object3D::flags_`, i.e. `OBJECT3D_FLAG_HIDDEN`
  (USA source `Object3D.cpp`). It is not a "polled" predicate: it writes nothing through
  an address. 201 acts on the same bit by character identifier.
- **571**: same slots, mask `0x10` of `Object3D::flags_` — the **"no blob shadow"** bit:
  `b = 0` sets it, `b≠0` clears it (`ov_001::02161524`, `EnableFlag/DisableFlag(0x10)`), and
  its three EU readers — `func_ov017_0218dba0` (Character_DrawShadow), `ov_017::02195bbc`,
  `ov_017::021973e8` — skip `MaybeGetShadowSource`/`GetRadius` and the submission
  `func_0208f87c` when it is set. The handler also sets/clears bit `0x40` of a type-2
  placement, whose reader is still `[unknown]`. Always called with 570; 175 calls in the 53
  chapter-2 scripts of stage 2.1-6 (`build/evidence/re-trigger-stb-ch2/report.md`). The port
  draws no blob shadows: no rendered effect.

None of these five natives is marked `port:`.

400 displays a message by identifier or string; 405 exposes the wait state
(`ev03030:fn@0xe3c` loops while it is 1), and 558 reads the answer separately.
The documented YESNO path uses 0=yes, 1=no, without generalising to the variants.
The orbital camera takes azimuth, relative height and total distance, not a pitch.
726–728 load/restore sound resources and play an SE index, not flags.

Utility functions are compiled into the file, not provided by the engine; in
`ev03030`: wait for `n` frames (`while (n >= 0) { n -= 1; yield; }`, `fn@0x58`) and
display a message, waiting for it to end (`fn@0xe3c`).

## Interpreter (`dq9-core`, J3)

Implementation: `crates/dq9-core/src/script.rs` and `script/`; headless trial:
`cargo dq9re script <archive|event|stage> [--quiet]` (`data/event/ev01130.gp2`, `1130`,
`1.1-3`), which plays the scripts with a dummy application that ends every wait
immediately.

| Module | Role |
|---|---|
| `script/vm.rs` | the machine (`Stb_Run` and its helpers), without natives; `port:` markers |
| `script/natives.rs` | native number → `Event`, and the state the scripts poll |
| `script/event.rs` | the `Event`s: fades, messages, actors, camera, sound, cast declarations |
| `script/load.rs` | event number → archive, entries and texts; scenario stages |
| `script.rs` | `Script` (entries played one by one, `step`, `signal`) and `Director` (event task) |

**Machine.** Function-by-function translation of `ov_017::021d4980…021d4e38` (addresses are
in the comments and in the `port:` of `vm.rs`): 8-byte `(type, word)` values, a
single area for globals, stack and frames, type 3 (address) values being indices into this
area here, so that a native writes its result like `StbArg_SetInt`: through the received address,
without touching the type. ROM limits: stack of 0x80 values, globals included, and 0x200
frames (`Event_InitStb`, `ov_001::021538d4`). The game does not check the former; here an
overflow, a wrong type (`FUN_0200159c(-1)`, the game's fatal error), an integer division
by zero, an out-of-area address or a loop of more than one million instructions without
`yield` stop the script with a `Fault`, never a panic. **[unknown]**: the effect
of a division by zero on the DS (the `_s32_div_f` routine is not analysed); **[hypothesis]**
`sin`/`cos`: the game converts to double and calls a software routine (`0200c578`,
`02009424`, `02008dcc`), reproduced by `f64::sin`, which may differ in the last bit.

The interpreter is a resumable machine: `Vm::run` stops at `yield` (0x17) and restarts at
the next instruction, like `Stb_Resume`. Operations 0x10 to 0x12, 0x15 and 0x17 have no
effect while word `+0x40` is set (`Vm::set_skip`); op 0x1c clears it and suspends when it is
set, and does nothing otherwise. No code sets `+0x40` outside the interpreter in what has
been read:
**[hypothesis]** it is a cutscene skip (the skip test `ov_001::02156858` moves
`EventState_Run` to state 0xe and sets `+0x15c`, read by native 595). Not used by
the application.

**Event task.** The driver functions are in `ov_001` (names in
`re/symbols.txt`): `Event_InitStb` creates the machine, `Event_StartEntry` (`Stb_Start` then
`Event_UpdateActors`), `Event_Resume` (`Stb_Resume`, then the queues of the 24 actors and of the
camera; at the end `Event_End`). The order established by the data (the 30 scripts from 1.1 to 1.3):

1. entry **200** (`prepare`): the only one calling 566/567/568 (74 + 25 + 20 calls);
2. `Event_QueueLoads`, then `Event_BuildScene` build the declared cast;
3. entry **100** (`main`, field `+0x4a`, `EventState_Build`): all the staging;
4. entry **300** (`finish`, field `+0x4e`, `EventState_Finish`): state restoration.

The three numbers come from the event record (values 9 to 11 of the list, 100,
200, 300 everywhere). **[unknown]**: the call of entry 200 has not been found (`Stb_Start` has
only two callers in `ov_001`, for 100 and 300); its rank before the build is established
by the data only. An entry absent from the script (most often 300) does nothing
(`Stb_Start` returns -1). Native 538 chains the next event (`EventTask_Update`): the
`Director` replays it before the other pending events, and `Event::Ended` tells
the application to fire trigger 11, as the task does.

**Waits.** No native blocks: the script loops on an address output with `yield`.
The script therefore itself raises what becomes busy when it queues work (405 after 400, 204
after an actor command, 301 after a camera command, 507 after 506) and
the application lowers it through a `Signal` (`MessageClosed`, `ActorIdle`, `CameraIdle`,
`Preloaded`, `Answer`); the outputs only the application knows (actor pose 543/544,
current animation 234) are in `Runtime`. Fades have no end predicate: the
scripts count updates (840 returns `Frame::ticks`, 2 by default, see
[stb-natives.md](stb-natives.md#time-and-units-j0)). A message whose number is missing from the
script's table displays nothing and waits for nothing (`ov_001::0215e2a4`): real case in `ev21595`
(message 1).

**Natives.** 96 of the 120 prologue natives are handled: those that act yield a typed
`Event` (arguments decoded like the handlers, game units), those the scripts
poll answer from `Runtime`; 502, 503, 512, 587 and 724, which only
manage DS memory or hardware (like 706 to 709), are ignored without
report; the others are reported **once** (`Event::Unimplemented`) and counted, never
fatal. Identifiers outside the table ranges (`0–9`, `100–122`, `200–240`, `300–328`,
`400–421`, `500–603`, `700–738`, `800–845`) are ignored as in `Stb_CallNative`. 596
(`StbNat_GetActorStatus`, `ov_001::02161ab8`) looks up the 566 declaration whose second
byte equals the argument: category (`byte0 >> 4`, 1 local hero, 2 other character, 0 otherwise)
and state; absent: -1 and 2. The state of a declared character (0 here) comes from its animation
controller **[hypothesis]**. Mode 10 of 566 binds the party's **guest** (`characters.md`, § The guest);
mode 9 (reads `E+0x116`) is not modelled **[unknown]**.

**Result on the prologue** (`cargo dq9re script 1.1-3`, test `prologue_scripts_run_to_completion`):
the 30 scripts run to completion, with no machine error, from 56 updates (`ev01140`) to
3,579 (`ev21500`, 1,023 events, about two minutes at 30 Hz; it chains `ev21507` via
native 538); every `Text::Id` message
exists in the script's table; 6 natives remain without a modelled effect in `dq9-core`:
547, 571, 581, 582, 809 and 815 (the same as "unidentified" in
[stb-natives.md](stb-natives.md)); 547 is the battle transition the application plays, 571 and
581/582 only flags of shadows that are not drawn, 809 two objects of the hero's winged form and
815 an integrity probe. Native 559 now writes the `+0x490` signal read by
trigger condition `0x1f`; this write must precede the end-of-cutscene trigger.
This is
not an emulator validation: order and durations are not compared against melonDS.

## On-screen execution (`dq9-core::cutscene`, `dq9-app`)

Implementation: `crates/dq9-core/src/cutscene.rs` (cutscene state, no I/O, tests),
`crates/dq9-app/src/event.rs` (`EventPlayer`: `Director` + rendering), actors and movements in
`dq9-render` (`AnimatedScene::add_actor`…); usage and per-cutscene result in
[`app/events.md`](../app/events.md). No game function is ported in full
(no `port:` marker): these are behaviour models drawn from the natives
([`stb-natives.md`](stb-natives.md)) and the data. The points below are what the
30 prologue scripts require; this is not a comparison against melonDS.

**Established by the data** (checks on the 30 scripts, `cargo dq9re script`):

- Event list (`eventlist6.bin`, `eventlist_lv5.bin`, records 102): value 4
  is the cutscene's map (`ev21500` → 1112 `M01M12`, `ev21520` → 20101 `F01M01`, `ev01130` →
  4105 `X01M05`), values 12 to 15 the hero's starting position (x, y, z) and angle, all
  zero (or integers) when the script places the characters itself (`dq9_core::script::load::place`).
  The first record of stage 1.1 in `eventlist_lv5.bin` is `21500`
  (`stage_opening`).
- The 566 declarations number the cast members by their `attach` field: member
  `n` is that of the binding slots and actors numbered `n` (`ev01130`: actor 0
  = hero, `attach 0` mode 0; actor 1 = NPC 105, `attach 1` mode 5; actor 2 = model
  `effect/ev999990700.chr`, `attach 2` mode 2; `ev01330` declares 3, 4, 2, 1 in that order).
  Modes: 0 the hero, 2/3/6/7 a model (or sprite) with a given path, 4/5 a map NPC by its
  number (`reference`). Mode 4 too: `Event_BuildScene` looks it up in the NPC table
  (`NpcTable_FindById`) and reserves a `Chara_Get` slot for it ([stb-natives.md](stb-natives.md#effects-executed-on-screen-j3));
  its movements (`stand`, `walk`, `talk_loop`) come from the NPC's archive and the event's
  packages.
- An explicit binding (202) targets a character by its type: 4 with character 0 is the
  hero, 1 with a negative identifier a model loaded by 200/228/233, 2 a map object.
- A clone (228) sees the animation packages later added to its original model: in `ev21507`
  character −5 (clone of −4) plays movements only −4 receives (`LoadModelArchive`),
  likewise −12 in `ev21500`. `RemoveAnimationPackage` is called for each.
- The opening camera (572, `eye`/`lookat`) is carried by a polygon-less model
  (`ev01000cc000.chr`, `ev01000c000.chr`, movement `cut_00`/`cut_01` of a slice of the
  `nsbca` file of the type-0 package): the eye and the target are the bones of that name in the posed model, in the
  actor's frame. At the 0x10a/4096 scale every loaded model receives, the eye and target of
  `cut_01` land a few units from the characters the script places shortly before (eye
  (−11.75; 12.35; −14.58), target (−27.40; 0.65; −9.20), characters around (−27; −0.3; −9));
  at scale 1 they would be 400 units away.
- Every model loaded by 200 (`0215b72c`), cloned by 228 (`0215ba64`) or monster loaded by
  233 (`0215ca4c`) is a new `Object3D` with `SetScale(0x10a, 0x10a, 0x10a)`: constants
  `0x10a` read in overlay 1 at `0215b9c0`, `0215bb38`, `0215ccd8`. The third argument
  only selects the allocator (`021658b8[selector]`). Native 211 (`0215c330`)
  multiplies its three floats by 4096.0 (`0215c3e4`) and writes the absolute scale
  (`Object3D::SetScale`, `020374f0`, `+0x5c..+0x60`). Check: the old rule "selector 1
  → scale 1" rendered the villagers, horses, Aquila and monsters (`s058`, `s064`,
  `s066`, `s067`, `s070`, `z063a`…) in `ev21500` 15 times too large and pushed the camera away from its carrier
  `ev01000cc000.chr` (edges of the starry sky visible); with 0x10a, `--event 21500` and
  `--event 21520` are framed (`build/evidence/cutscene-load-scale/`, before `before_late.png`
  `ad50fc44cb16`, after `after_late.png` `4a1e9b1c9077`, sky `after.png` `7d25b277dc0d`).
- A cutscene's messages are closed sometimes by the player (the script loops on 405), sometimes by
  native 401 after a duration (`<CEN>` texts of the cinematics, frame removed by 410).

**Hypotheses** (marked in the code):

- An actor's commands are grouped into six channels (position, rotation, animation, scale,
  alpha, radius); the game's eight queues have not been mapped one to one. An instant command
  takes no tick, the actor is idle when all channels are empty; 210 does not block,
  224 and 213 wait for the current movement to end (end = the end of the slice reached
  once, including for a looping movement).
- Camera durations (304 to 322) and path durations (217) are counted like the actors'
  (2 ticks per unit); the half field-of-view angle of 532/580 is the game's (15° by default); the
  roll 327 rotates the up vector around the line of sight, positive towards the right of the image.
- `Event_BuildScene` does not itself bind the starting position of a map NPC: it keeps
  its place until the first command, and gets it back at the end of the cutscene.
- Fades: the "main" engine is the 3D screen; a locked engine (112, 114, 116) ignores
  simple fades (100, 101, 105, 106, 107) until a fade that unlocks it
  (117 to 122); the state returns to normal when the last cutscene ends.
- Lighting: the duration of 578 is counted like the actors' (2 ticks per unit, the game
  multiplies it by `s16(02010218(save))`, ≈ 33 ms); the phase forced by 588 is taken at the start of the
  phase, without fading to the next; 579 and 808 change the application's time of day
  (map reloaded afterwards). The phase of basic maps is set as on entering
  an area (`settle_basic_entry`) only when the script does not force it.
- A model attached to a bone (235) is drawn in the parent's frame × the bone matrix
  (`HeroRig::bone`, `actor_bone`), its own pose being relative to that bone; the parent's scale
  is inherited **[hypothesis]**, which the scripts reset to 1 for the attached model. The bone
  is the one of the pose the **next** scene step draws (`actor_bone_next`, `hero_bone_next`):
  the cutscene is presented before `AnimatedScene::step` evaluates the models, and the bone of
  the current frame is one tick behind the parent's vertices (see `characters.md`, "Faces hung
  on a bone"). The nodes are presented parents first, so a motion a parent starts this tick is
  already the one its attachments read.
- The bubble (541) is a sprite placed on the ray through the DS screen pixel (actor
  projection offset by `(−6, −76)`), slightly in front of the actor, at a scale of one texel per DS
  pixel **[hypothesis]**: the game draws it in 2D over the image.
- Placements 574/575: `Scene::build` builds an instance for every model or
  object placement, including those hidden by the chosen time (`Instance::hidden`, bit `0x4` of `+2`).
  The hidden instance has a zero scale but keeps its original matrix (`SceneInstance::home`,
  `0x02013168`); 574 and 575 change the scale and translation from this state: a 575
  alone moves the placement without showing it, 574 shows it at its new position (in either
  order), until the map is reloaded, like the game which keeps the record's
  fields. Collision placements have no instance: their wall/floor change
  is not applied and the report counts it (`collision placement`) since the
  "remaining cutscenes" batch.
- Captions (409/411/413): `W+0x9a8` gives the hold; `020658b8` varies `W+0x9b0` by
  `0x8444` per frame up to `0x1f0000` (60 frames per fade), `02066d00` derives the text alpha
  from it. `0206b6c8` moves the window to `(192 − (lines − 1) × 20 − 8) / 2 − 16` (411) and
  `02045608` picks base effect 10/12/11 from `W+0x99c` (native 554) and cuts the beep when
  `W+0x19b2 == 0` (413). Executed by `Talk`: quad alpha,
  centred text when 410 has removed the frame, blips filtered; the message counter is
  **frozen** during the caption (`020657c8`: the action does not close before 401, 405 stays 1).
- Three-bone camera (552): `0204a170` follows the source's `eye` and `lookat` and sets the target on
  `foot`; the latter is turned every three updates towards its displacement. Executed by
  `Camera::ThreeBoneCamera` and `EventPlayer::drag_three_bone` (`event/camera.rs`); its
  capture at frame 1820 of `21507` shows the change of viewpoint, without melonDS comparison.
- Door (584): `02018b44` finds the area's `(block entry, identifier)` placement;
  `02018310` sets the target angle to `+6434` (90°) and the speed to `409` per update. Executed by
  `Event::OpenDoor`: rotation of the placement visible at frames 2900→2960 of `21500`; the sound
  (index into `g_DoorSeTable` depending on the area's low nibble) is still reported.

**Executed since J3**: lighting and time (578, 579, 588, 589, 548/549, 808) and fog (804)
via `dq9_core::cutscene::SceneLight`; bone attachments (235, 236); named movements of map
NPCs; script 2D sprites (521/522); bubbles (541/542/561); placements (574/575);
movements 545/546; palette (238); camera return (328) — details and evidence in
[stb-natives.md](stb-natives.md#effects-executed-on-screen-j3).

- Screen swap (109/110): `Cutscene::screen_swapped` keeps `POWCNT1` bit 15 across
  events; `screens::field/overlay` and `app.rs` (window and capture) put the field and the
  window on the other screen.

**Not executed** (reported by `--events-report`): 815, 581, 582 and 809 have no
established visible effect or no drawn object; 571 sets the shadow flag (`Object3D` bit `0x10`,
read by `Character_DrawShadow`) and the engine draws no blob shadow. Native 547 (battle
transition) is executed by the battle scene (`app/battle-scene.md`); the door sound (584)
is played. 560 is executed as the wireless session test and answers 1 without a session
(chapter 2 scripts poll it 20 times: `stb-natives.md`); 573 destroys the object of a type 2/6
slot (`ev02900`), and the runtime drops it.

## Prologue chaining (`dq9-core::scenario`)

What chains the cutscenes is established (EU ROM, Ghidra, `cargo dq9re triggers`):

- `ev21500` → `ev21507`: the script's native 538 (`Director`).
- `ev21507` → `ev21520`: the end of `ev21507` fires trigger 11 of `M01` (`8 : 21507`), whose
  action `0x78(26)` is **a scripted battle**, not an unknown task (`trigger.md`, § Scripted
  battles: `Trig_RunDeferred` case `0x78` fills the battle task `+0x3718`, number 26 in
  `eventbattle.bin`). Victory fires trigger 15 (`12 : 26`), which starts `ev21520`
  (`triggerM01.bin` and `triggerF.bin`). The application shows the battle scene, then the
  J4 stand-in declares it won (`scenario::stand_in`) until `dq9_core::battle` is wired.
- `ev21520 → 21521 → 21522 → 21596`: natives 538; map changes (`F01M01`, `X01`,
  `X01M01`, `X01M05`) requested by the scripts from the event list
  record. At the end of `21596`, trigger 11 of `X01M05` raises flag 337, gives item
  22159 and hands control back to the player.
- After that, everything comes from triggers: conversations (trigger 0 then 1 on close:
  `Field::talk_ended`), areas (2), doors and warps (17, 6), arrival (20, 3), and trigger 11 of
  cutscenes (follow-up, stage `0x84`, transport `0xe1`/`0x85`). Example: `21591` (going down to Angel
  Falls) starts from the conversation with NPC 101 (`6 : 101`, `11 : 193`, `16 : 0` → `0x77(21591)`),
  ends with `0xe1(1100)`; `21592` starts from the arrival trigger (3) of `M01` at stage 1.2;
  `21593` from a conversation (NPC 99) and ends with `0x84(1, 4, 1)` (stage 1.4) and `0x85(4105)`.
- Full run: `dq9-app --new-game --headless --auto [--pilot]` (`app/new-game.md`); the continuous route to event 2750 is the next section.

## Chapter 2 route (continuous play, J4)

`dq9-app --new-game --fight --seed 7 --headless --auto --pilot --route 2750` (or
`powershell -File scripts/chapter2-route.ps1 -Name route -Route 2750 -Steps 3000000`) plays a new
game from the prologue to the end of event 2750 (room 1110, area 20, `0x23(5)`) with the real
battle engine, the real conversations, doors and warps, and the facility screens of the
application: the Hexagoon's defeat branch (events 16, 22510), its win (event 15, 2550, 2555) and
the 2.5/2.6 scenes. Without `--route` the pilot is the story pilot, as before, and the headless
traces keep replaying (roaming off).

**The route mode** (`crates/dq9-app/src/app/auto/route.rs`; a stand-in for a player, not a game
feature) switches the roaming monsters on, as in a window run, and adds three things to the
story pilot, none of which injects state (stats, gold, items and flags are the game's):

- *The bar.* A fight lost (a set battle, or a roamer: the journal's `wipe-out` map change) records
  the party's strength at that moment, the sum of the levels and what the roamers' step reads of
  its gear (`roaming_party_strength`). The story's offers wait until the party exceeds it, and
  meanwhile the pilot walks to the nearest roamer of a field (`F01`) and fights it. Then it goes
  back to the room where the story was interrupted (a fall in a field does not move that room),
  where what it had done there is forgotten, so its exits and conversations are tried again. The
  pilot knows no level the Hexagoon asks for: it knows that it lost at a strength.
- *Healing.* When a member is under 3/5 of its HP: the inn, if some NPC of a room the pilot knows
  offers one at this story point (the line the game's own `dialogue::select` picks opens
  `<INN=n>`); else a medicinal herb from the bag, used through the field menu (Items, the herb's
  row, the target: `Services::press`); else a trip to the NPC whose line opens `<SHOP=n>`, where
  Confirm buys the first row (the herb) until six are in the bag or the purse is empty. The
  screens are the application's (`services.rs`), driven by presses.
- *The way.* A floor can have two stairs and one way on (D01M02): when no exit of a room leads on,
  the entrance used is booked as a dead end and the pilot goes back out by it. Every map load
  shuts its doors, so a room entered again forgets the doors opened on the earlier visit (the
  first full run stopped at 2.6.4 in front of door 0/8 of M01M10, where NPC 98 waits for 22594).

**Established by the runs** (`build/evidence/j4-chapter2-route/route3.*`, sha256 of `route3.out`
`42a6508514b5`, seed 7, main `cd399c5` + this branch: pid 4440, exit 0, `stopped: event 2750 ended
(route reached) after 3119.2 s of game time`, story 2.6.5; `route2.*` is the same trajectory,
960 s wall, `route1.*` the run that stopped at 2.6.4 before the door fix):

- *No inn from step 1 to 6 of chapter 2.* The records of NPC 7 (Ivor, `M01B0`) for those steps hold
  no `<INN=n>` line (`dq9re talk data/scenario/M01B0.gp2 007_en.bin --step 4`: his lines are about
  his father); the inn lines are those of step 7, of chapter 3 and of the quest 193 records (they
  need quest 193 at state 2 or 3, which this route never sets). The HP the story gives at the
  Hexagon is the village shop's medicinal herb (8 gold; NPC 19, `M01M03`, `Step 1..=99`), and the
  wipe-out's revival on map 1106 with the purse halved (`fight.rs`).
  `the_inn_is_shut_from_2_1_to_2_6_and_the_shop_is_open_all_along` pins both.
- *The Hexagon's floors hurt.* `D01M02`–`D01M04` roam level 5 monsters (`dq9re encounters
  D01M04`): the level 1 hero (13 HP) is wiped out on `D01M04` before the door of `D01M05`
  (probe: `run19` inputs, then the pilot with roaming on; the party comes round on 1106).
- *What the Hexagoon needed* (scripted battle 2, monster 300, stage 30215): lost at Lv 4, 5, 6 and
  7 in 3, 5, 6 and 4 rounds, won at Lv 8 (527 experience, 53 max HP) in 7 rounds (175 experience,
  100 gold) with 5 HP left, after 112 roamer fights (110 won, 2 lost), 467 gold and 8 herbs bought
  at the shop in all (no inn stay). Before the first set battle the party was wiped out twice on
  the Hexagon's floors, at Lv 2 and Lv 3. Victory
  fires trigger 15 (`12 : 2`), `0x77(2550)`; the end of 2550 warps to 7100; the end of 2555 does
  `0x84(0, 2, 5, 1)`: story 2.4.5 → 2.5.1. The loss (16) sets track flag 4: NPC 203 then offers
  context 194 (`0xb(194)` → 22510 again).
- *After the win*, from the events: 2620 (NPCs 5 and 6, twice), 2600 and 2610 (1102, twice), the
  story goes 2.5.1 → 2.6.1; 2700, 22593 (2.6.2); 2720 (2.6.3); 2730 (NPC 93, 2.6.4); 22594 (NPC 98
  behind door 0/8 of 1110, `take_item(22160)`, 2.6.5); area 20 of 1110 at substep 5 (`0x23(5)`)
  starts 2750, whose end warps to 1100 (`0xb1`, `0x85`). Natives these scenes call that stay
  without effect are only those with no drawn object (`stb-natives.md`): 550 and 556 (the hero's
  weapon and shield), 571/581/582 (shadows). 417, 421 (window shake), 560 (session test) and 573
  (a slot's object destroyed) are executed.

**`--events-report 2.1-1` after the chapter 2 gaps batch**: **49 complete, 1 partial**. The
row left is `2535`+`22510`, whose only gap is the placement requests `(0, 28)`/`(0, 30)` that
`D01M05` does not hold and the original also drops (its `574` handler returns 0 when
`Zone3D_FindPlacement` finds nothing; evidence `build/evidence/j4-ch2-gaps/maps-area7100.txt`,
`ebe06d855b4a`). The script run (`cargo dq9re script 2.1 --quiet`) leaves 7 natives
unimplemented — 509, 547, 550, 556, 571, 581, 582 — all without a drawn object except 547,
which the battle scene plays. Before the batch the report was 47/50 with 573 and 417 as gaps
(`build/evidence/j4-ch2-gaps/events-report-2.1-1-before.txt` and `-after.txt`; the intermediate
run that implemented 560 alone shows why cast modes 11–13 matter, `-intermediate-560-573.txt`).

**[hypothesis]** `D01M02`'s west stair (arrival from warp 0 of `D01M01`, at `(-7.8, 0.26, 13.35)`)
is a dead end for the pilot: from there its walkable grid finds no way to the exit to `D01M03`,
from the east stair (warp 1) it does; the map was not checked against the original.

Open (not the pilot's): the application's map-load hook for the gate pair (`app.rs`, `gate_pair`)
applies placements `(0, 13)` and `(0, 15)` on every map, and `M01` and `F01` have such placements
(`dq9re map M01`: ids 13 and 15 of block 0), whereas `func_020ae7d4` starts with a guard on the
loaded map (`*func_02012fe4() != uRam020ae88c`, return).

## Open questions

- Natives still without a role (815): "unidentified" table of
  [stb-natives.md](stb-natives.md#angel-falls-prologue-natives-used-j0). 560 is identified: the
  wireless session test (`ov_001::02160a00`).
- 417/421: the drawn offsets are established, but the consumers of `W+0x40` (cleared by the
  draw) and of `W+0x19cd` (set by `0206b804`) are not found.
- Palette of 238: modes 1 and 2 are not observed; objects of 809 and shadows of 581/582
  **[hypothesis]**.
- Nature (30 Hz or 60 Hz) of `currentNumTicks_`: [hypothesis] VBlank, not demonstrated.
- Resolved on the chapter-2 slice: op 0x16 (an opaque compiler region label; the
  interpreter's case is empty), op 0x1c (a skipped region's terminator; `+0x50` is read
  nowhere), the routine record's second word (reserved zero, unread) and native 571 (the
  "no blob shadow" flag, its EU readers found). What the compiler encoded in 0x16's word is
  not recoverable from the ROM, and the skip word `+0x40` still has no writer in the corpus.
- Unknown fields of the event lists.
- Caller of entry 200 and origin of `+0x40` (skip) in the event task.
- Door 584: area low nibble (sound index 200–204) not read, sliding branch (bit
  `0x20`) and reverse direction not modelled. The placement bit `0x40` written by 571 has no
  reader; 839 (`+0x265`) does not appear in the prologue (only
  `ev28920`) and is therefore not driven in v0.1.
