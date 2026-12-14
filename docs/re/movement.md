# Hero movement and ground

`dq9-core` reproduces the on-foot movement of the party leader as the `ov_017` code computes
it: bit-exact `fx32` arithmetic (4096 = 1.0), one step per game update, no
I/O. Four modules: [`fx`](../../crates/dq9-core/src/fx.rs) (hardware divider and square root,
vectors,
angles), [`movement`](../../crates/dq9-core/src/movement.rs) (`Hero`, d-pad, speed, sliding),
[`collision`](../../crates/dq9-core/src/collision.rs) (`.col2` meshes, grid, floor ray,
sphere against walls) and [`camera`](../../crates/dq9-core/src/camera.rs) (`L`/`R` rotation).
ROM and NARC resolution is supplied by the caller. Map resources come from
[`collision.md`](collision.md) (format); doors, regions and warps are tested by
`dq9_core::field` ([`map-archive.md`](map-archive.md), "Doors, zones and map
changes"), which receives the hero's pose after `Hero::step`.

## What is ported

A `Hero::step(world, keys, camera_yaw, ticks)` follows `ov_017::0218e210` for the party
leader, in game order:

1. **Generic update** (`PartyMember_Update` `0x02037d98` → `Character_Update`
   `0x020332bc`): the model turns toward the wanted heading by `0x324` per tick (exact stop on
   the target, `0x02033720`); speed rises by `0x28` per tick up to `0x189` (or falls back
   toward 0); **the tick's displacement uses the previous tick's speed**, limited to
   `0x189 × (1 − |model/heading gap| / π)`, along the wanted heading (not the model angle:
   the hero's `0x100` flag); finally gravity subtracts `+0xac` from `y`
   (`0x0203349c`).
2. **D-pad read** (`Hero_ReadDirectionInput` `0x02038148`), *after* the movement: a pressed
   key therefore only moves the hero on the next tick. Heading = `table[direction] + camera
   yaw`, table `0x020e90b8`. Diagonals have priority, then up, down, left,
   right (up + down = up). No key: idle state, speed decreases.
3. **Map collision** (`ov_017::0219344c`, see below), in two half-passes
   when the hero has covered more than `0x333` (0.2 unit) during the tick;
   the game gets there at 3 ticks: `0x189 × 3 = 0x497`, while 2 ticks (`0x312`) stay
   below the threshold.
4. **Sliding along the hit wall**: if the hit wall (triangle stored at `+0xe4`) and
   the displacement remain above `0x27`, the wall heading (`FX_Atan2` of its normal) is
   compared to the wanted heading: below ≈ 145° (`10294.4`) that heading is kept; beyond 90°
   (`0x1922`) the heading becomes the wall's ± 6772.6 (≈ 95°); if the actual displacement is
   within 643.4 (≈ 9°) of that heading, the wanted heading becomes it (`0x0218e4a0`–`0x0218e5a4`,
   floats read from the ROM).
5. **Displacement bounds**: a movement below 5 on each axis is cancelled; the
   distance covered after collision does not exceed the one before (`0x0218e5a8`–`0x0218e658`).

`ticks` is the number of frames elapsed since the last game update
(`GameState+0x3c4`, capped at 3, 2 at start): field logic runs at 30 Hz, 2 ticks
per update. The outer loop of `dq9-app` stays at 60 Hz (VBlanks); on each VBlank
`App::run_steps` increments `tick` then runs `Hero::step(..., 2)`, `Field::step`,
the gait and the render instance only on odd `tick`s, the pose being held on the
intermediate frame. Audio, doors, messages, event VM, camera and `runtime.step` stay at
60 Hz. `tick` is the game's free-running VBlank phase: it is reset to 0 only by
`start_new_game`, never by a map load, a save or a return of
control. Steady-state speed is the same (5.76 units/s), and so is the speed ramp-up of
`0x28` per tick.

This cadence is checked on the real ROM by
`field_cadence_holds_the_pose_and_matches_the_original_every_vblank` (`app/tests.rs`): from
the pose `(1.756; −3.041)`, raw angle 0, speed 0 in `X01M05`, odd steps give the
exact raw angles 0, 1608, 3216, …, 12868 and the fx `z` of the original capture, even
steps holding the pose byte for byte (camera included). The first VBlank only reads the
d-pad, the first displacement is on the third field step (VBlank 5) and the U-turn settles
on the target at VBlank 19 (review
`build/v01-20261107/review/cadence-30hz-field-review.md` §7).

**[hypothesis]** `Field::step` (hence `step_doorways`) also runs once per
update, like `Field_CheckRegions`: the door approach counter, at
`APPROACH_FRAMES = 3`, then fires event 17 on the 4th call, i.e. 8 VBlanks. The static call
chain (`0x020d6cb4` → `ov_017::0218b688` → `0218cbd4` → `Field_CheckRegions`) does not
give the main loop cadence; the melonDS measurement (4 VBlanks ⇒ field at 60 Hz,
8 ⇒ 30 Hz) is still to be done. Do not re-gate `field.step` alone without that measurement.

**`--screenshot`/`--frame`** ([`tools.md`](tools.md)) is a preview path outside
`App::run_steps`: it keeps `Hero::step(..., 1)` per requested frame and does not claim to
reproduce the cadence. Game paths (window, Web, driver, replay) all go through
`run_steps`.

**[hypothesis]** scaling discrepancies (`0x28` ground hysteresis, half-pass rounding)
are negligible at this cadence.

### Stairs and the run cycle (`j4-stair-run`)

Reported by hand-playing: on stairs the hero did not really run. Cause (established, with the
falsified alternatives): the application gave `Gait::from_speed` the **horizontal** distance
covered per update, and that function played `walk` under `RUN_SPEED = 5.0` units/s. The movement
itself is right: along the ramp the hero covers the top speed (`0x189` per tick = 5.76 units/s,
3D), but a slope of normal `y` = `n` shortens the horizontal part to `5.76 × n`. The collision
ramp of `X01M05` (4105; triangles `ny = 0xd05` from `(±1.45, −0.35, −5.5)` to
`(±1.45, 2.15, −9)`, 36°) gives **4.68 units/s** (4.67/4.70 alternating), under 5.0; every
update of the climb and of the descent played `walk`, the flat floor beside it (5.76) played
`run`. The gentler 26° ramp at `z ≈ 10..12` of the same map gives 5.13–5.16, 3 % over the
threshold, which is why only steep stairs showed it. The same threshold also played `walk` for
the four updates of the speed ramp-up on the flat (1.17 … 4.69).

Falsified: (1) the **falling state** toggling on step edges: `Hero::is_walking()` stays true on
every update of both walks (it only drops with `started_falling`), the speed stays `0x189`;
(2) a **`.col2` face read as a wall** cancelling the motion: the displacement along the slope is
5.75–5.76 units/s on every update, with no `slide_along_wall` heading change; (3) the
**position snapping between steps**: the ramp is a plane, `y` rises/falls 0.11 per update,
monotonically; (4) the **30 Hz cadence**: both gaits are chosen once per update in `run_steps`,
flat and stairs alike; (5) the animation clock restarting: `HeroRig::set_gait` only restarts a
clip when the gait changes, and the gait was a constant `walk` along the whole climb, so the
cycle played continuously, just the wrong one (the one that changes it is the first update past
the ramp-up). Measured, not
assumed: `dq9-app --map X01M05 --start=0,-2 --walk "-z:2" --frame N` printed `motion Some(Walk)`
at frames 64 and 80 (on the ramp) and `Some(Run)` at 20, 44 and 100 (flat) before the fix, and
`Some(Run)` at all five after it, with identical positions.

The game does not look at a speed: it plays the animation of the character's **state**
(`Character_UpdateAnimation` `0x02033de4`: `stand` for state 0, `run` for state 1; `walk` only
from scripts, `characters.md` § "Motions"). `Gait::from_speed` now maps any movement to `run` and
only a hero that does not move to `stand` (the previous threshold was a **[hypothesis]** of
`characters.md`, now refuted). Not modelled: the game's state also stays `run` while a held key
pushes the hero against a wall, and `stand` while the speed decays after the key is released; the
application derives the gait from displacement, so it stands in the first case and runs in the
second. Passing `Hero::is_walking()` to the gait would model both **[hypothesis]**, it needs the
application call sites (`app.rs`, `native.rs`).

Check: `crates/dq9-core/tests/stairs_rom.rs`
(`the_hero_runs_the_staircase_at_the_flat_speed`, real ROM) walks the hero north up and south
down that ramp, asserts the state, the 3D speed on the flat and the horizontal speed `5.76 × 0xd05 /
4096` on the stairs, and pins the end positions bit-exact (`[0, 7119, −33928]` and `[0, −981,
−14741]`, fx32; the route digest and parity are unchanged since no movement code changed);
`dq9-render`'s `a_moving_hero_runs_on_the_flat_and_on_stairs` pins the gait for those speeds.

### Collision (`CollisionWorld::resolve`, `ov_017::0219344c` / `02192b48`)

- A *piece* is a placed `.col2` (position and angle of the placement). The game works in the
  piece frame: position − piece origin, rotated by −angle (`MTX_RotY33_`,
  `MTX_MultVec33`), vertices = file integers `<< shift`.
- **Triangle selection** (`0x0204c040`, `Collision::query`): query box
  `[x ± radius/2, y − 10 … y + height, z ± radius/2]` (hero radius `0x1000`, height `0x1800`,
  `ov_017::0218f064`); test against the mesh bounds, then grid cells (see
  [`collision.md`](collision.md)) and the box of each triangle (six nibbles of its attribute
  word); at most 0x60 triangles. The box is not rotated with the piece (as in
  the game): **[hypothesis]** floor pieces have no angle.
- **Ground**: vertical ray from `y + 0x1800` to `y − 0xa000` against faces with normal `y >
  0x800`; the highest one (interpolated height), then the exact point on its plane (`0x02032090`,
  12-bit t: a few units of noise on `y`, like the game) + `0x199`. The hero takes the
  highest ground of the pieces if it is less than `0x800` (0.5) below him, or less than `0x1000`
  above; `y` only changes if the gap exceeds `0x28`. A ground more than 0.5 below him does not
  carry him: eight rays at 0.25 unit around confirm there is no nearby ground, the
  hero falls (`+0xac` grows by `0x51` per frame up to `0x1000`; reset to 0 on the ground).
  No ground at all: the hero stays in place (no falling into the void).
- **Walls** (`0x020315c8`): sphere of radius `0x800` centered at `y + 0x800`, against faces with
  normal `y ≤ 0x800`; first pass: segment from the center along −normal (sphere
  radius); if it crosses the triangle, the center is pushed to `radius` from the plane; second pass:
  closest point on the triangle (`0x02031d30`) for edges and vertices. A corner trap
  (nearly equal normals, `0x800 < n·n' < 0xfd7`) sends the sphere back to its previous position.
- The values at `0x021d62d8`, `0x021d62f8` (eight edge rays), `0x020319e0`/`e4`, the
  sliding floats and the heading table are read by `tests/movement_rom.rs`.

### Field camera (`dq9_core::camera::FieldCamera`, `0x020a213c`)

`L` (`0x200`) adds to the yaw, `R` (`0x100`) subtracts, by `trunc(0.0015 × Δms × 4096)` (202 at 33 ms);
the yaw cannot enter the band `(π/4, 7π/4)`: it stops at its edge. `L` and `R`
together bring the yaw back to the base yaw at `0.00225 × Δms × 4096` per update (stop at
`0x28`). The application (`Q`/`E` in orbit) measures the yaw from the one on map entry.
The application initializes the orbit with the constructor values (`0x0202df78`): distance 11,
eye 6 units above the target, vertical field of view 30°. The target follows the hero's position
+ half his height (0.75), like `FieldCamera_Update` (`0x020a213c`). Framing the
bounds of the whole map remains reserved for free flight (`F`); `F` in orbit restores following.

**The map decides whether the buttons turn it.** On every map change
`ov_017::0219e234` reads the map's `maplist9.bin` record byte `+0xc` (kind in bits 0-3, bit 7
below): when the kind is 0 (a terrain region, the `F` maps — `K03` is the other kind-0 map)
**or** bit 7 is clear, it sets bit 4 of the camera's `+0x244`; otherwise it clears it.
`FieldCamera_Update` reads `L`/`R` only when bit 4 is clear, so those maps keep the camera at
its home yaw. `dq9_core::camera::rotation_allowed(byte_c)` is that condition and
`FieldCamera::new(byte_c)` stores its result: a locked camera still follows the hero and
finishes a return, but ignores the shoulder buttons. Over the 871 maps of the list, 82 are
locked (65 kind 0, plus 17 maps whose `+0xc` bit 7 is clear: `E01M01`…`E01M11`, `X03M01`,
`X04`, `O00`, `O01`, `F99M01`, `F99M02`) and 789 turn. This is **not** the code letter:
`F07M02` and `F34M01` are kind-2 interiors that turn, `F99M01` is locked.

The lock is observed on original states stored in
`build/evidence/j4-vegetation-billboards/` and in this batch's
`build/evidence/j4-fmap-camera-lock/`: `F02` (20002) keeps `+0x244` = `0x10` and `L`/`R` change
nothing, the Stornway exterior (`C01`, 100) and church (`C01M09`, 109) keep `+0x244` = `0` and
the same hold turns the camera; a scan of the melonDS states under `build/` (121 with a field
camera, 9 maps) finds the flag exactly as the rule predicts, with no mismatch. Bit 1 of
`+0x244` is a **different**, transient lock: a message window or a warp menu sets it
(`ov_017::021a7378`, `ov_017::021a9454`, `ov_017::021b2388`), so it is not a map rule.

**[pending]** `dq9-app` still builds its camera with `FieldCamera::default()` (unlocked), so
`Q`/`E` turn it on every map. The exact hook is in
`build/evidence/j4-fmap-camera-lock/app-hook.md`: `load::MapEntry` carries the record's
`+0xc` byte and the map load builds `FieldCamera::new(byte_c)` instead.

The headless driver, the pilot and the parity replays never hold `Q`/`E` (the camera turn
reads the window's held keys, and a replayed record only feeds the pad): the lock changes
nothing on those paths, and `scripts/parity.ps1` stays 2/2 with the same accepted entries.

A cutscene keeps the field camera parameters; a map change in the
chain replaces that return point with the destination's. The last cutscene state is
applied **before** restoration, then the target joins the hero at his final pose: no
inactive presentation can reinstall the last close-up. Free flight, for its part, recovers
its viewpoint without following the hero. The projection of cinematic cameras stays separate.

### Out of scope (not ported)

Characters pushing the party leader (`ov_017::0218df50`, `0218dfd8`), 8-triangle colliders
of zone objects (`ov_017::02193290`), maps `0x1131` and `10000`, terrain record copied
onto the character (`02033f6c`), cave mode (`+0x23b8`), vehicle branch of `0x02017da0`,
snapping on oriented zones (`0x0201e90c`), stylus, ladders (`0x020385a8`), events
that take control, animations (states other than idle and walk), widened wall radius of flag `0x20`.

## The party's companions (`0x020391ac`)

The other members follow the leader through a queue of positions. Facts read in the ARM9 code
(EU addresses) and checked on a melonDS state:

- **Who follows whom.** `PartyMember_Update` (`0x02037d98`) runs the generic update and, for an
  object whose `+0x1c9` is not 0, `0x020391ac` (followers); the object at 0 (the leader) reads
  the d-pad instead. `+0x1c8` is the **index of the member it follows**, `+0x1ca` the leader's,
  `+0x1c9` its own (`0x02039858`/`0x0203986c`/`0x02039880`). `ov_017::02190884` (party
  formation) and `ov_017::0218f064` set the chain as each member of the party list following
  the previous one. **Observed**: `build/melonds/dq9.ml1` has four members, order
  `[0, 3, 2, 1]`, and objects 3, 2, 1 hold `+0x1c8` = 0, 3, 2 (chain `0 ← 3 ← 2 ← 1`).
- **The queue.** Sixteen (x, z) pairs at `+0x1d0` (8 bytes each), head `+0x1cb`, tail `+0x1cc`
  (indices modulo 16), started `+0x1cd`. Every member is created at `Save_Warp+0x10`, the point
  the party arrives at (`ov_017::0218f064`), then placed by `Object_Place` (`0x020399c0`), which
  **empties the queue** (`func_02039d24`, `0x02039d34`: head = tail = 0, started = 0, the
  0x80 bytes of points zeroed) and sets bit 2 of `+0x1ce` on a follower; the queue of the four
  is therefore empty and they stand on one pose in the state above. (`func_02037d10` alone
  writes head = −1; that is the transient value the placement then clears.)
- **Feeding it.** The first update in which the followed member's animation kind `+0xc0` is 1
  to 5 starts the queue and records its position; after that, a point is appended whenever the
  followed member is farther than **`0x800` (0.5 unit)** from the newest one. While the
  follower **and** the member it follows are both down (bit 0 of the status word `+0x130`) and
  fewer than three points wait, the spacing becomes **`0xe66` (0.90 unit)**
  (`iRam02039714`).
- **Walking it.** The follower walks to the **oldest** point (queue's tail) and consumes it
  within **`0x801`**; it stands when nothing is queued and **the member it follows** is within
  `spacing + 0xb33` (**1.2 units**, 1.6 while both are down) — beyond, an empty queue still
  walks.
- **Speed.** `+0xb4` is set by the queue's length `(head − tail) & 15`: **`0x9d`** under two
  points (2.30 units/s), **`0x189`** at two (5.76 units/s, `0x02039710` — the same as the
  leader), **`0x24d`** at three or more (8.63 units/s, `0x02039718`): a companion further behind
  runs faster. The acceleration `0x28` and the turn `0x324` are the character's own
  (`0x02032e68`); the facing is `Character_SetFacing(atan2(target − position))` (`0x02033844`),
  an exact angle, not one of the eight d-pad headings.
- **Freezing.** Bit 0 of `+0x1ce` (set by `0x02039894`, cleared by `0x020398a4`) makes the
  follower rule return without moving; bit 2 is set on followers in a party of four.

**Modelled** (`dq9_core::party::{Trail, PartyField, Follower, SceneFormation, Status}`,
`Hero::step_toward`, `Hero::snap_pose`): the queue, the chain (member *i* follows *i − 1*,
the leader being 0), the spacing (the down pair's too), the arrival, the three speeds and the
catch-up; the field update runs on the same 30 Hz
update as the hero (`App::step_field_party`, `app/map.rs`) and in the original's order
(`0x02037d88`: the generic update first, then the rule, which sets the facing and `+0xb4` for
the next one), each follower placed by `CollisionWorld::resolve` like the leader. `PartyField::step`
takes the leader's model angle `+0x54` and state byte `+0xbe` beside its pose, and each companion
passes its own on to the next one. Three branches of `0x020391ac` come before the queue:

- **State 2.** A followed member in state 2 (`+0xbe`; the battle transition) makes the companion
  take state 2 (`Character_SetState(2)`) and the rule returns before the queue, the facing and
  `+0xb4`. When the followed member leaves state 2, the companion is set back to 0 and the rule
  continues in the same update. The mirror is the **state byte**, not a geometric axis; the
  state-2 sub-object reattachment (`ov_017::021917f0`, two offset sets) is visual and not
  modelled. The application has no state 2 of its own yet (no battle transition), so
  `app/map.rs` passes `u8::from(hero.is_walking())` (0 or 1): the mirror is exercised by the
  tests and ready for a caller that sets the state.
- **Scene formation.** While the **leader's** `+0x26c` is not 0 the rule returns before the
  queue too. `func_020398b4` (`0x020398b4`) fills the 0x64-byte block at `+0x26c` and
  `func_02038508` (`0x02038508`) clears it; the step is `+0x26d`. Steps **3 to 5** copy the
  leader's pose onto the companion on all three axes, empty its queue (`func_02039d24`,
  `0x02039d24`) and set the inherited alpha to 31. Steps **0 to 2** turn it towards the
  leader, walk it at the leader's top speed `0x189` until one unit (`0x1000`), and fade that
  alpha: `SetInheritedAlpha(0x1f − +0x268)`, then `+0x268 += 1.5 × ticks` (`0x3fc00000`),
  held at `0x1f` — the companion disappears as it joins the walk. The block describes the
  field's **traversal walk**, not a cutscene: `Object_Place` (`0x020399c0`) builds it on a
  map arrival whose warp links two nodes (mode 1, step 2), and `Field_CheckType9Zones`
  (`ov_017::021975e4`) on a type-9 zone (mode 1, step 0, after three walking frames);
  `func_02038598` (`0x02038598`) advances the walk (2 → 4 or 5 past the destination, 5 ends
  it, 6 is a map change). Model: `SceneFormation`, `PartyField::set_formation`,
  `Follower::alpha`, `Field::check_type9`.
- **Airborne.** The own fall speed `+0xac` (`bVar10`) is not 0: the companion copies the followed
  member's model angle `+0x54` into its facing `+0xae` and model angle `+0x54` at once
  (`0x02033874`, no `Character_TurnToFacing` turn), takes state 0 (`Character_SetState(0)`,
  `0x02033b78`) instead of walking, and still feeds and consumes its queue. `Hero::is_airborne`
  / `Hero::snap_facing`.

**The catch-up gate.** `func_02046b08` (`0x02046b08`) answers whether
`GameResources+0x36fc` — a linked list of 8-byte nodes with a byte id (`func_020469b4` links
one, `func_02046b24` reads the head's id; the quest and warp handlers push nodes), the
**field-task list [hypothesis]** for the nodes' meaning — is empty. `0x020391ac`
catches an **empty** queue up with the leader only while it is: with a task linked (a door
walk, a quest update, another control task), a companion whose queue is empty stands.
`PartyField::set_field_tasks` is that input, empty (the field) by default.

**The down flags.** `0x020391ac` reads bit 0 of each member's live status word,
`(**(u32 **)(member + 0x130)) & 1`, never the HP; `func_02010088` (`0x02010088`) reads the
record's own copy, `(*(u32 *)(*(member + 0x138) + 0x14)) & 1`. The pair diverges:
`func_020482e0` (`0x020482e0`) sets both on lethal damage (HP 0 and bit 0, keeping bit 2)
but a non-lethal zero (`param_3`) leaves HP at **1** and the word alone; `func_02048228`
(`0x02048228`) only raises the HP, so a knocked-out member healed this way has HP above 0
and stays down; `func_02048150` (`0x02048150`) writes the HP and clears every bit but 2;
`func_02082d6c` (`0x02082d7c`) ORs the record's `+0x13E` bits into the live word on load,
independently of the HP it copies (the battle's `func_02048b0c` rebuilds it from the live
block's `+0xA8`, bit 0 only). Model: `party::Status` (`DOWN`, `KEPT`, `damage`,
`heal`, `restore`, `from_record`), carried by `Character::status` (the live word) beside the
record's saved `+0x13E` byte, which `Character::from_record` seeds it from.
`PartyField::step`'s `down` argument is that bit, leader first (two members down space their
queue wider); `app/map.rs` and the `--screenshot` preview compute it from each member's
`status`, never from `hp == 0`. The battle now writes the word at its exit
(`func_02048b0c`, `Character::settle_battle`; `docs/re/battle.md`, "The party's live status
word at the fight's exit"), so a member knocked out by a fight reads down in the field; the
church's Resurrection and a wipe-out (`func_02010604` → `func_02048150`) clear it.

A party of one has no companion and its path is unchanged. Tests:
`dq9-core` `party::trail_tests` (spacing, stop, sharp turns, speeds, catch-up, the chain on a
flat floor, an airborne companion copying the leader's angle, a state-2 member mirrored through
the chain, a formation snap and walk with both members down, the formation walk's advance and
end, a down member against a dead one, the status word against `hp == 0`, the field-task
gate), `party::tests` `the_record_status_flags_seed_the_live_word_at_load`,
`a_battle_knockout_writes_the_live_word_the_field_and_church_read`, `crates/dq9-core/tests/type9.rs`
(the type-9 trigger: three walking frames, the side bit, the missing link, the default no-op,
and the `.bmbl` reader on `D07M01`/`M01`) and `app/map/tests.rs`
`the_party_follows_the_leader_and_a_party_of_one_does_not`.
`dq9-render/tests/real_rom.rs` `a_companions_inherited_alpha_is_per_model`.
Evidence: `build/evidence/field-companion-app/` — `tests.txt` (`42bee9d7fd98`, the core
party and church tests, the type-9 traversal tests, the render alpha test and the app's map
tests), `verify.txt` (`80e6f8d8a3f8`, `verify.ps1 -RequireRom` green), `parity.txt`
(`aa327ee14913`, 2/2), `m01-solo.png` (`1cac3a28f20f`, the default path's party-of-one
capture) and `d07m01-type9.png` (`3a3467e474d1`, the map with linked type-9 zones loading).
The formation's own batch:
`build/evidence/field-companion-formation/` — `trail-tests.txt` (`315e1b3172ef`, the
twelve rule tests), `verify.txt` (`cf3b7013d766`, `verify.ps1 -RequireRom` green),
`parity.txt` (`575504c44a2f`, 2/2), `rule-functions.txt` (`322ef7d3330f`, the four status
functions and `func_02046b08`) and `formation-callers.txt` (`5a6e97061cd5`, the two setters);
the earlier `build/evidence/field-follower-angle/` `trail-tests.txt`
(`f353dfdd4bf4`, the airborne angle copy and the state-2 mirror), `rule-constants-rom.txt`
(`70513af85763`, the ROM words at `0x02039710`/`14`/`18`) and `parity.txt` (`3684903c445e`,
2/2); `build/evidence/v3-party-companions/` `trail-tests.txt` (`880b33f6f306`),
`four-member-trace.txt` (`996109dd0f76`, 314 fx moved per update at queue gap 1),
`m01-four-walking.png` (`5343c16b9a17`) and `m01-solo.png` = `m01-solo-after.png`
(`1bb6b7def044`).

**Not modelled** (each is marked where it would show):

- The formation's other effects: the hidden flag `+0x1ce` bit 2 it sets with `0x1f`, the
  transition it starts with `func_02037d88`'s `+0xb2` timer, and the scene camera sides
  `+0x26f` are not driven. **The caller is wired through type-9 zones:**
  `Field::check_type9` reproduces `Field_CheckType9Zones` (`ov_017::021975e4`) — a walking
  leader inside a type-9 zone whose `+0x2e` link names another type-9 zone's `+0x2c`, facing
  the zone's axis (bit 0 of `+0x31` flips it) past `±0xccc`, for three frames — and
  `app/map.rs` starts mode 1, step 0; `PartyField::advance_formation` then runs the walk
  past its destination and clears it (`func_02038598`, 2 → 4 → 5 → `func_02038508`). Read
  from the `.bmbl`: `dq9_core::field::type9_zones` keeps the `0x74` values 0, 1 and 3 that
  `dq9_formats::map::Regions` drops (20 maps carry linked pairs, e.g. `D07M01` 1 ↔ 2). The
  `Object_Place` branch does **not** fire: every `0x72` warp leaves `Save_Warp+0x6c` at `-1`
  (`Field_WarpFromRegion`, `ov_017::0219c6f4`, writes the entry to `Save_Warp+0xb`), so only
  a traversal's `func_02038598` step 6 sets it. The walk's destination block (the linked
  zone's vectors) is not carried: the port's arrival already stands at the destination, so
  the formation snaps instead of moving the leader through the passage. The leader's
  d-pad vector (`GameResources+0x4438`) is approximated by its model angle.
  The inherited alpha is drawn: `AnimatedScene::set_companion_alpha` writes the follower's
  value to its own merged model's materials (the rigs are opaque, so the original's combined
  `inherited × own / 31` is the inherited value), which `app/map.rs` passes every field update.
- The field-task list itself: the port has no node walk, so `set_field_tasks` takes the one
  task the field queues — the type-1 warp's door task (`ov_017::0219cd98`, task 8) — and the
  list is empty on every other frame.
- The battle's live word is written at the fight's exit, not per hit: `battle`'s fighters keep
  their own HP and status block, and `App::settle_battle` rebuilds each member's `Status` from
  the HP the write-back left (`func_02048b0c`, `Character::settle_battle`). Record bits 1 and 2
  are assumed to be the live word's own (no other party-record `+0x14` writer was read). The
  church's Resurrection and a wipe-out clear the word through `Status::restore`
  (`facility/church.rs`, `func_02010604`); the field's heal (`func_02048228`) is still not
  called by any service.
- The wall-push of `0x0218df50`/`0x0218dfd8` (leader) and of the companions against each other,
  as for the hero.

## Starting position

A normal save does not store the hero's position: it gives the map (id `11476`,
e.g. 109 = `C01M09`) and the game places the party at the map's starting point,
record `0x6e` of its `.bmbl` (`Party_Place`, `ov_017::0219c598`;
[`save.md`](save.md) § "Position on resume"). `dq9_core::state::GameState` derives the
pose from it (`hero_pose`) and `dq9-app --save` places the hero there (`Hero::at`), snapped to the ground found
by `CollisionWorld::ground_height` (`0x02018fcc`, `0x199` above, like the game). The game
sets the wanted heading and the model angle to the starting angle (`0x020399c0` → `0x02033874`) and
sets speed to 0: `Hero::place` does the same. A map without a record, a pose from another
map or no save keep the provisional point computed from the collisions
(`CollisionWorld::spawn`). Position and heading equal melonDS's on the demo (109) and on
the same save repointed to map 100.

## Code analysis

Obtained with `scripts/ghidra-dump.ps1` (decompilation of `ov_017` and the ARM9 into
`build/decomp/`). European addresses; names in `re/symbols.txt`.

### Who moves the hero

- `ov_017::0218d8cc` does not move the hero: it builds `field+0x4438` (d-pad direction
  in world space), read by ladders and dialogue.
- The party leader's movement goes through `ov_017::0218e674` (loop over members) →
  `ov_017::0218e210`.
- `0x020a654c` → `0x020a75fc` (keys + `Character_Update`) acts on the object `GameState+0x32c`,
  **null** in the `field.ml1` state: it is not the hero on foot (**[unknown]**: vehicle?).
- Order of `PartyMember_Update` (`0x02037d98`): `0x02052af8` (generic update,
  `Character_Update` via a jump table at `0x02048144`) then `Hero_ReadDirectionInput`
  then `0x020385a8` (ladder).

### Input → heading (`0x02038148`)

- Direction code `+0x250`: Up+Left `0xc`, Up+Right `0xd`, Down+Left `0xe`,
  Down+Right `0xf`, Up 8, Down 9, Left 10, Right 11 (keys `0x40`, `0x80`, `0x20`,
  `0x10`).
- Heading = `table[code-8] + camera yaw`, reduced to [0, 2π]; table `0x020e90b8` in fx32 radians
  (4096 = 1 rad, π = `0x3244`, 2π = `0x6488`): Up π, Down 0, Left `0x4b66` (3π/2), Right
  `0x1922` (π/2), Up+Left `0x3ed5`, Up+Right `0x25b3`, Down+Left `0x57f7`, Down+Right
  `0x0c91`. Convention: direction = (sin θ, 0, cos θ); the camera at yaw 0 looks toward −z.
- With a key: state 1 (walk), `Character_SetFacing` (`+0xae` = heading). Without: state 0.

### `Character_Update` (`0x020332bc`)

Fields: `+0x44` position fx32 ×3, `+0x54` model angle, `+0xac` fall speed,
`+0xae` wanted heading, `+0xb0` rotation speed, `+0xb2` current speed, `+0xb4` max
speed, `+0xb6` acceleration, `+0xbe` state. Initialization values (`0x02032e68`, read from the
ROM; `ov_017::0218f064` writes `0x324` and `0x189` for party members): rotation
**`0x324`** (≈ 0.196 rad / tick), max speed **`0x189`** (393/4096 = 0.096 unit/tick =
**5.76 units/s** at 60 ticks/s), acceleration **`0x28`**.

Speed is read **before** its update (`ldrsh r4, [r8, #0xb2]` at `0x0203355c`, then
written without re-reading); it rises by the acceleration without capping (`0x190` after ten
ticks), then drops back to `0x189` when the excess is less than the acceleration.
Deceleration can go below 0 for one tick (zero movement: displacement requires a speed
> 0). Gravity: `y −= +0xac`; below `−0x32000`, `y` is reset to `+0x32000`.

### Field camera

Camera object: `+4` eye, `+0x10` target, `+0x70` yaw, `+0x74` dy, `+0x78` distance. Default
(`0x0202df78`): yaw 0, dy `0x6000`, distance `0xb000`. `Camera_SetOrbit` (`0x0202e5e8`):
eye = target + RotY(yaw) · (0, dy, √(dist² − dy²)). `FieldCamera_Update` (`0x020a213c`): the
target is the character's position `+0x21c` + height/2 + offset `+0x22c`. Constants
(`0x020a2708`…`0x020a2724`): `0x020a270c` = 0.00225, `0x020a2714` = 0.0015, `0x020a2710` = 4096,
band `0xc91`/`0x57f7`, `0x020a2720` = `0xccc`, `0x020a2724` = `−13516`.

### Arithmetic

`FX_Div` = `((a << 32) / b + 0x80000) >> 20` (hardware divider, truncation; zero divisor: 0),
`VEC_Mag`/`VEC_Distance` = `(⌊√(4 Σ v²)⌋ + 1) >> 1`, `VEC_Normalize` = `⌊√(4 Σ v²)⌋ ×
⌊2⁵⁶ / Σ v²⌋` then `(· · v >> 32 + 0x1000) >> 13`, product and scalar `(a·b + 0x800) >> 12`,
`VEC_DotProduct` and cross product rounded once on the sum, `FX_Atan2` via the
129-entry table `0x020ed460` (`round(4096 · atan(i/128))`, verified), sin/cos via
`0x020e9460`. The piece rotation (`0x020c3260`/`32f8`) is a 64-bit sine/cosine truncated
to `fx32` after float conversion; the port evaluates `sin`/`cos` in `f64` on the argument
`0x6487 − angle` (one less than a full turn, like the game): **[hypothesis]** bit-identical,
possible one-unit discrepancy on rotated pieces.

## melonDS comparison

The existing states `build/melonds/before.ml1` and `moved.ml1`, produced in `C01M09`, expose
the VBlank counter and the hero's position: (0.210; 0.120; −1.380), then (−2.853; 0.106;
3.854), 1969 VBlanks apart; they are not aligned and do not validate speed.

**Speed measurement** (`scripts/melonds-state.ps1 -Save build/sav/demo.sav -Settle 8 -Keys
"A:0.2,idle:1.5 ×4, B:0.2,idle:1.5 ×3, Down:0.4"`): the four `A` scroll the Stornway church
dialogue up to the menu, the three `B` close it; the hero, at (0.210; −1.380)
facing north, receives `Down` for 0.4 s then 0.5 s of idle before the state. Position read from RAM
(`GameState+0x3ac` → object, `+0x44`): **Δz = 2.361**, final heading 0 (facing south). The port, same
starting position and heading, same inputs: Δz = 2.095 for 24 key frames at 60 Hz
(2.287 for 26) and 2.168 to 2.360 for 11 to 13 updates at 30 Hz (`ticks = 2`): the gap to the
measurement is on the order of the jitter frame of posted messages (0.096 unit per frame); the
provisional model (4 units/s, no acceleration or U-turn) gave 1.6. A second measurement
(`Down` 0.9 s) did not move the hero (the dialogue was not closed in time): **a single
measurement, ± 1 frame**; frame-by-frame validation is still to be done.

## Remaining work

All non-ported entries of "Out of scope"; smoothed following and camera zones
(the default orbit and direct hero following are applied); a position-by-position
comparison at equal frame count under melonDS.

The driver now judges its waypoints and goal in **3D** (§ "Return from 1.2.1");
the grid links two neighboring cells only if the floor height gap stays below `STEP_HEIGHT`
(0.75, `crates/dq9-app/src/app/auto/nav.rs`), so a continuous ramp or staircase, never two
stacked walkways; the edge is additionally validated by `Hero::step`. A cell can carry several
floors. Remaining: the melonDS comparison of the return route and the measurement of the
`Field::step` cadence for doors (§ "What is ported"). The driver's connectivity probe
(`edge_pass`) keeps `ticks = 1`: it is a traversal test, not the field cadence.

`cargo dq9re map --reach` ([`map-archive.md`](map-archive.md#viewing-the-collision-dq9re-map---image---reach))
replays `Hero::step` on a 0.5-unit grid and renders the components by visible height:
it is the tool to use before announcing a route, rather than a BFS that only compares
`x/z`. Two caveats: the fill grid is anchored on its starting point, so a very precise
`--to` can miss an already-reached cell (compare round points or
rerun from the other end); and the command loads the **static** map, without the
`0x95`/`0x96` requests of a trigger.

## Real player run of the prologue (walking evidence)

The headless driver walks (`Hero::step`, collisions, doors, partner search) and the
trace of its inputs can be replayed without it:

```powershell
cargo run -p dq9-app --release -- --new-game --headless --auto --pilot `
  --checkpoints build/checkpoints.jsonl --trace-inputs build/inputs.jsonl
cargo run -p dq9-app --release -- --new-game --headless `
  --replay build/inputs.jsonl --checkpoints build/replay.jsonl
```

- **22,670 fixed steps** in `inputs.jsonl` (d-pad and action key per frame); the replay without
  driver gives **the same checkpoints byte for byte** (sha256
  `3da80263943fe45ab8bde29c4b23657bc2b82102fea2de09d2fb4db59f57e2a8`) up to story 1.1.2.
- The tower batch (main `8d41723`) extends the trace to **26,681 fixed steps** and to story
  **1.2.1** (end of 21510 at 391.12 s), recorded in
  `build/v01-20261107/tower/coordinator-fixed-pilot-inputs.jsonl` and its points
  `…-checkpoints.jsonl` (log `…stdout.txt`, errors `…stderr.txt`). The driver arrives there
  on `4101` at 407.67 s via warp 0 of `4103`, then stops at 444.7 s: that is the return
  described below.
- **First player control** at 210.42 s: `X01M05`, area 4100, 1.1.1, global flags
  `{337, 1450, 1451, 1452, 1453, 1454, 1461, 2721, 2751}`, step flags `{1}`, hero
  `(0.660, -0.250, -3.610)` — the six cutscene flags and the two map flags match the
  melonDS state `build/orca/oracle/bat6.ml1`; nine global flags remain unknown
  (`trigger.md`, § "Remaining unknowns").
- Walked steps: conversations 1140 and 1130 in `X01M05` (210–295 s), warp 9 to `X01M07`
  (312 s), library double door pushed then opened (two leaves, 331–334 s), area 2
  added by event 20 (event 1150), NPC 130 (1600), return through the door to
  `X01M01` (356 s), NPC 127 (1170) at 369.8 s → **story 1.1.2**.
- The driver stopped at 377.8 s on `X01M01`: its **probes in the eight directions** from
  y 8.25 and y 11.25 cap at y 11.25. It is not only the probe: an exhaustive walk
  from the story pose (`(2.77; 11.25; 18.19)`) **and** from the map's starting
  point (`(0; 8.25; 30)`), with edges validated in 3D (`Hero::step`, climb
  ≤ 1.0, drop ≤ 10), also caps at y 11.25. The thin wall `X01A01S1` (block 0, instance 16,
  normal `+x`, `x 0.018..0.105`, `z 15.42..18.99`, `y 9..14`) separates the terrace from the foot of
  the ramp leading to the `0x72` warp **type 0** (no. 9) to `X01M03`. The `0x73` zones of
  **type 1** are **inert** (no reader in `Field_CheckRegions`, see
  `map-archive.md`): it is neither a lift nor a task 8. The cause is not a
  missing connection but a **scripted barrier** the port did not apply
  (next §). `NavGrid` collects all floors of a column
  (`CollisionWorld::floors`) and validates each edge in 3D (`Hero::step`, 3D distance to the
  neighbor): an edge that only slides under a terrace is rejected.
- Limit of the trace: the driver gives directions with the game camera at angle 0 and the
  replay forces that same heading; it proves the headless route in our engine, not a
  melonDS controller replay with manual camera.

### Ramp barrier (actions 0x95/0x96, placement 16)

The barrier `X01A01S1` is **placement 16** of block 0 (instance id, not resource
number 12). The trigger that lifts it is in `data/scenario/triggerX01.bin`:

```
$ cargo dq9re triggers X01 --story 1.1
room 4101 1.1..1.1 event 11: if 0x8(1170) then 0x68(set_track_flag,4) \
    0x95(hide_object,0,1048576) 0x84(advance_track,0,1,1,2)
room 4101 1.1..1.1 event 20: if 0x9(4101) 0x23(1) then 0x96(show_object,0,1048576)
room 4101 1.1..1.1 event 20: if 0x9(4101) 0x23(2) then 0x95(hide_object,0,1048576)
```

The operand `1048576 = 0x00100000` carries the placement id in its high half: `16`. The
European decompilation (`Trig_RunAction` `0x02061c14`, cases `0x31`/`0x32` = actions
`0x95`/`0x96`) calls `Zone3D_FindPlacement` (`0x02019518`, block entry = `arg`, id =
high half) then `func_02013390(placement, arg, 0|1)`, which sets or clears bit `0x4` of
`placement+2` and sets bit `0x40`: exactly what native 574
(`StbNat_SetPlacementHidden`) does. The collision query reads that bit: `Zone3D_PieceTriangles`
(`0x02017da0`, `iVar3+0x28` = parent) returns 0 triangles if the piece's node, or one of its
parents, has bit `0x4` of `+2` (`(*(ushort *)(iVar3 + 2) & 4) == 0` then the loop over the
parents), exactly the state our `piece_hidden` walks. Event 11 at the end of 1170
therefore hides the barrier **just before** advancing the track to 1.1.2; load event 20
shows it at substep 1 and hides it at substep 2. Map loading
is faithful: on the melonDS state `build/melonds-height/probe.ml1`,
`cargo dq9re map X01M01 --state …` compares the 17 instances (placement 16 included, at
the origin) and concludes "the loaded blocks match the assembly"; only the trigger's effect
was missing.

Fix: `CollisionWorld::set_placement_hidden(block, id, hidden)` makes the placement and its
subtree invisible to queries (ground, walls, `floors`, `resolve`), with a
`revision()` counter; `set_placement_position` moves the subtree for native 575. Action
`0x95`/`0x96` produces a `Request::SetPlacementHidden` request (immediate, before deferred
actions) that the application applies to the collision and to the drawn instances; natives
574/575 follow the same path for collision placements, including from the
`--events-report` report, and the driver drops its ground grid when `revision()` changes or
when it enters a map (its fresh collision restarts at revision 0). The collision
tests cover hide/show, the non-matching block, the parent hiding its
descendant, subtree movement and rotation of a moved parent; the ROM tests
play the real request of event 11 then the continued walk to `X01M03`.

Verification: `fmt`, `clippy --all-targets`, the workspace tests on the real ROM
and the wasm build are green (including the application's 28 tests, run with the ROM
and an explicit save). Collision evidence, no teleport and no lowered wall:

```powershell
# NEGATIVE control: the static map keeps S1 (placement 16 is only hidden by
# event 11 at the end of 1170, which this command does not play); "not reached" is
# therefore expected and does not prove a port defect.
cargo dq9re map X01M01 --reach=2.77,11.25,18.19 --to=-8.226,13.97,16.379
# 9320 nodes, y 4.249..11.251, "not reached" — negative control on the static map

# From the west of S1, on the ramp, the 3D fill reaches the warp and climbs to y 23.118
# (still the static map: S1 is still there, the ramp is on the right side).
cargo dq9re map X01M01 --reach=-1.25,12.42,17.5 --to=-8.226,13.97,16.379
# 9542 nodes, y 4.249..23.118, "reached"

# POSITIVE control of hiding: the application test plays the real request of event 11
# (placement 16) then the hero's real walk to X01M03:
cargo test -p dq9-app trigger_1170_hides_the_tower_gate_and_the_hero_walks_to_x01m03
cargo run -p dq9-app --release -- --new-game --headless --auto --pilot
# observed: 1170 ends at 334.45 s (story 1.1.2); map 4103 is reached at
# 336.40 s via warp no. 9, then 4109 -> 4103 -> 4104; 21510 (NPC 199) ends at
# 391.12 s (story 1.2.1). The return from 1.2.1 is described below.
```

The negative control and the application test do not measure the same thing: the first
loads the **static** map (S1 visible, no `0x95` request), the second plays the real
request of event 11 and the hero's walk. No `--reach` CLI option hides a
placement: do not present the static map as the game state after 1170.

## Return from 1.2.1 to the bottom of the Observatory

The driver reaches story **1.2.1** at 391.12 s (end of 21510 on `4104`), comes back through
`4103` then arrives on `4101` at 407.67 s at `(-3.9; 12.47; 16.75)`, on the upper ramp.
It used to stop there at 444.7 s. The cause is **in the driver**, not in the collision:

- the plan leads to `0x72` warp no. 8 of `4101` (box `(0; 5; 29)`, 4×4×2 → `y 3..7`) whose
  standing ground is at `y 4.25`. The follower tested its waypoints and goal in
  **`x/z` only**: arriving at `(-0.16; 8.25; 28.97)`, 0.26 from the goal in `x/z` but **4
  units above**, it declared the goal reached, pushed the warp's zero heading for 20
  frames then gave up ("no way out at Vec3(0.01, 4.25, 29.17)", stderr of
  `build/v01-20261107/tower/coordinator-fixed-pilot.stderr.txt`);
- the connection exists: the `4.25` landing connects with the terrace (`--reach` from
  `0,4.25,29` covers `y 4.249..11.251`), and warp no. 8 is reachable from the landing by
  going through the double door `class 0, number 3` (`4101`, record `0x74` #14, zone
  `0x73` #13 centered `(0; 5; 30.5)`, flag `8` = `FLAG_WARP`);
- the exits to `4105` from `4101` (`0x72` no. 7 at `(0; 1; 34)`, doors 0/6 and 0/7 at
  `(0; 1; 35)`) are **below** the landing (boxes `y -1..3` and `-0.5..2.5`): no plan
  reaches their cells from `4.25`, and it is not a defect to fix by widening
  the height tolerance. The return goes through `4107`;
- the exit log was keyed by `(map, destination, story)`: **one** failed exit
  to `4107` also forbade the doors to `4107`, hence the oscillation
  `4101 ↔ 4103 ↔ 4109 ↔ 4104` then "no walkable way back through map 4101 to 4105".

Fixes (`crates/dq9-app/src/app/auto.rs`, nav grid in `app/auto/nav.rs`, code held for central
checks):

- `LEVEL_REACH = 0.8`: a waypoint or goal is only reached if `|Δy|` is
  below it, in addition to the `x/z` distance. A wider tolerance (1.5 was tried)
  let the hero "reach" the first step of a staircase from the ramp above
  it, then push east without ever descending; 0.8 covers the half-climb of an
  edge (≤ 0.625) and the standing height (0.0999);
- cells blocked after getting stuck are remembered per **node** `(cell, floor)`
  and not per cell: a walkway above a passage is no longer forbidden along with it;
- the exit log distinguishes each exit (`class`/`number`, position, destination):
  a failed exit no longer forbids the others to the same map;
- a "in front of the door" support point must be on the door's floor (`|Δy| < 1.5`
  relative to the volume center): the landing above a door below is no longer
  proposed;
- a route exhausted without reaching the goal is **no longer** taken as an arrival: the
  driver replans from its position; if the grid refuses the plan, the goal is abandoned.
  Before, an empty route made it count the 20 exit frames and conclude "no way out"
  while the hero was still four units above the goal;
- getting stuck no longer stops the run: the goal is abandoned and noted as tried (same
  log as exits), the driver picks another one, and `Stop::Stuck` is only returned
  when nothing is left to try. A single replan per 45-frame window
  (`stall` reset to zero), so that learned cells differ instead of exhausting the eight
  replans in eight frames; the replan blocks the **node where the hero is stuck**, not the
  waypoint (already validated by the probe), so as not to forbid the goal itself;
- an exit whose walk failed is remembered **independently of the story**
  (`failed_exits`: map, destination, exit key): a failing objective is not
  replayed indefinitely after each flag change; the other exits to the same
  map remain attemptable.

These rules are generic: no exception per map, per step or per door.

Regression fixed: the test
`trigger_1170_hides_the_tower_gate_and_the_hero_walks_to_x01m03` starts from a fresh driver on
`4101` at 1.1.2; the first exit tried is warp no. 8 to `4107`, whose room is
**behind** the double door (the warp zone only contains `z 28..30`) and whose grid plan
turns out to be impassable. With the 3D arrival test alone, the follower followed that plan and
got stuck at `(17.0; 6.24; 28.73)`; the old follower stopped earlier (arrival in `x/z`)
and moved on to warp no. 9 to `4103`. Now the goal is abandoned and the next exit
(`4103`) is taken, which the test requires.

Physical descent evidence, without `NavGrid`, without teleport, without forced flag: the prefix
of the driver's run up to frame 24,460 (which puts the hero on `4101` at
`(-3.9; 12.47; 16.75)`) followed by 450 frames of d-pad only (right 90, down+right 60,
left 150, up 150) crosses the map through the bottom east, the landing and the door:

```powershell
# inputs: build/v01-20261107/return/replay-descent-4107.jsonl (25,442 frames, no A key)
cargo run -p dq9-app --release -- --new-game --headless `
  --replay build/v01-20261107/return/replay-descent-4107.jsonl `
  --checkpoints build/v01-20261107/return/replay-descent-4107-cp.jsonl
# observed: frame 24,460, map 4101, hero (-3.9; 12.47; 16.75), story 1.2.1;
# frame 25,299, map 4107, hero (0; 0.17; 16.9), story 1.2.1, cause
# "Doorway { class: 0, number: 3 }". sha256 c15c6b54… (inputs) and 192881e1… (points).
```

Result of the fixed driver on the 1.2.1 state, with the requested step cap:

```powershell
cargo run -p dq9-app --release -- --map X01M01 --chapter 1 --step 2 --substep 1 `
  --headless --auto --pilot --headless-steps 30000 --mute
# observed: 4101 -> 4107 via "Doorway { class: 0, number: 3 }" at 44.6 s; NPC 139 (Apus);
# 4107 -> 4105 via warp 1 at 59.9 s; then 4105/4106 and 4105/4107/4101; stop at 207.8 s
# on 4101. No teleport.

# Full driver from a new game, same rules, two minutes of play:
cargo run -p dq9-app --release -- --new-game --headless --auto --pilot `
  --checkpoints build/v01-20261107/return/full-return-cp.jsonl `
  --trace-inputs build/v01-20261107/return/full-return-inputs.jsonl
# observed: 407.7 s return to 4101 (1.2.1); 475.7 s exit to 4107, arrival at 485.8 s
# via door 0/3; Apus (NPC 139); 4105 at 500.9 s via warp 1; guardian 101 at 514.1 s;
# 21591 from 519.7 to 526.3 s then map 1100 (Angel Falls) via the warp of trigger 11;
# 21592, 1380, 1390, 1370 (village cutscenes); M01M08 at 582.4 s; stop at 665.2 s in
# free control on 1108, hero (-2.20; 0.10; 0.78). Story 1.2.1, track flags
# 0 {4, 7} and {0, 1, 3, 12, 13}. No teleport, no forced flag.
```

The corresponding physical path: go down the east flank (`8.25 → 6.14 → 4.25`), follow
`4.25` west to the landing `(0; 4.25; 31.1)`, enter south into the double
door → `4107`. In `4107`, Apus (NPC 139, event 0: `0x68(set_track_flag,0)`), then
`0x72` warp no. 8 at `(0; 0; 9.5)` to `4105`, the guardian (NPC 101, event 1:
`0xb(193) 0x10(0)` → `0x77` 21591), and 21591 → `0xe1` warp to `1100`.

Limits: the code is still to be committed after the central checks; the descent evidence is
a replay of our inputs in **our** engine, not a melonDS replay; order and durations are
not compared; what follows at `1100` (village quests) belongs to the village and
cutscene batches.

The step counts, times and positions above were measured before the 30 Hz field
cadence of `run_steps`. Since then, the driver still advances by a fixed 60 Hz step but field
logic only consumes the d-pad every other VBlank: trajectories stay in the engine,
but frame numbers and checkpoints may shift and must be
re-measured by the verification batch, without changing the driver's inputs.
