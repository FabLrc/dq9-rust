# Tools: Ghidra cache and USA source

Two scripts speed up reverse engineering: `scripts/ghidra-query.ps1` caches Ghidra's
answers and `scripts/decomp.ps1` maps a European address or name directly to the source
code of the American decompilation. Both work from a linked worktree: the tools, the Ghidra
project and the ROM are then read from the main repository when the worktree does not
contain them (they are ignored by git).

## `scripts/decomp.ps1` — EU address to USA source

The [DQIX/dqix-decomp](https://github.com/DQIX/dqix-decomp) decompilation is under the
Unlicense, but its checkout is not committed: it is expected in `tools/dqix-decomp` (or
designated by `-Decomp`). `re/functions.txt` provides the European functions (address,
size, category, decompilation name); the script finds the matching symbol in
`config/usa/arm9/**/symbols.txt`, then the source file in the module's `delinks.txt`. For
ARM9, the USA address is obtained by the inverse conversion of `usa_to_eur`
(`crates/dq9re/src/coverage.rs`): `-8` on `0x0200F3C0..0x0200FB30`, `-0x10` on
`0x0200FB30..0x020EEBE0`, unchanged elsewhere. Overlays and ITCM have the same addresses in
both versions.

```powershell
powershell -ExecutionPolicy Bypass -File scripts/decomp.ps1 0x02010250
powershell -ExecutionPolicy Bypass -File scripts/decomp.ps1 GameState::SetDayTimer
powershell -ExecutionPolicy Bypass -File scripts/decomp.ps1 ov_017::0218b5a0 -Context 20
powershell -ExecutionPolicy Bypass -File scripts/decomp.ps1 -List SetDayTimer
powershell -ExecutionPolicy Bypass -File scripts/decomp.ps1 0x02010250 -Decomp <path-to-dqix-decomp>
```

- An address is looked up as in Ghidra: largest start address less than or equal, as long
  as it precedes the next start. An overlay address requires the `ov_NNN::` prefix; an ARM9
  address that falls after the last function reminds you of it.
- A name is looked up first exactly (raw symbol, demangled name, then last component), then
  by substring. Several results give the list of candidates and exit code 2; `-List` prints
  addresses and names without an excerpt.
- `-Context N` prints N lines from the definition (40 by default). Non-demangled symbols are
  rendered by a minimal Itanium demangler (`_ZN...E`, constructors, destructors); an unknown
  name is printed as is.
- If the checkout, the symbol or the source is missing, the script says which and exits with
  an error (code 1): it does not invent a path. Many overlay functions do not yet have source
  in the decompilation, only a symbol.

Examples verified on November 6, 2026 on checkout `b5c617a`:

```text
$ scripts/decomp.ps1 0x02010250
eu    0x02010250  0x40  game  GameState::AdvanceDayTimer
usa   0x02010240  _ZN9GameState15AdvanceDayTimerEv
src   ...\tools\dqix-decomp\src\GameState\GameTime.cpp:28
    28: void GameState::AdvanceDayTimer()

$ scripts/decomp.ps1 ov_017::0218b5a0 -Context 4
eu    ov_017::0218b5a0  0x10  game  SetGameResources
usa   0x0218b5a0  _Z16SetGameResourcesP13GameResources
src   ...\src\Resource\GameResources.cpp:16
    16: void SetGameResources(GameResources* gameResources)
```

`0x02010250` is indeed `AdvanceDayTimer` in both versions (USA `0x02010240`);
`GameState::SetDayTimer` starts at European address `0x02010298` (USA `0x02010288`) and is
found by its name. The ITCM case is covered by the same path: `0x01ff8810` gives
`VRAMStagingManager::ZeroInitialize` in `src/Graphics/itcm/VRAMStagingITCM.cpp`.

## `scripts/ghidra-query.ps1` — Ghidra query cache

An `analyzeHeadless` query costs 5 to 30 s. The filtered result is now written to
`build/ghidra-cache/<key>.txt` and read back as is on the next identical call. The SHA-256
key covers:

- the command and its arguments;
- the ROM identity: canonical path, size and modification date (`DQ9_ROM`, otherwise
  `rom/*.nds` then the root, in the worktree or the main repository);
- the SHA-256 of `re/ghidra_scripts/Query.java`.

`cache: hit` or `cache: miss` is written to stderr; stdout stays that of `Query.java`.
`-Refresh` ignores the existing entry and rewrites it. An `analyzeHeadless` failure, or an
empty output (invalid arguments, locked project), is not cached.

```powershell
powershell -ExecutionPolicy Bypass -File scripts/ghidra-query.ps1 decomp 0x02010250
powershell -ExecutionPolicy Bypass -File scripts/ghidra-query.ps1 decomp 0x02010250   # cache: hit
powershell -ExecutionPolicy Bypass -File scripts/ghidra-query.ps1 xrefs 0x02010250 -Refresh
powershell -ExecutionPolicy Bypass -File scripts/ghidra-query.ps1 calls 0x02010250 0x02010298
```

Measured on November 6, 2026 on the local ROM and project, two identical calls to
`decomp 0x02010250`: `cache: miss` in 5,193 ms, then `cache: hit` in 289 ms, identical
outputs. The other forms (`xrefs`, `calls` with several addresses) ran successfully before
and after caching.

Limits:

- `re/symbols.txt` or the project analysis can change without changing the key: after
  applying symbols, `-Refresh` is required. `Query.java` is versioned by its content, the
  Ghidra project is not.
- The cache is local to the calling worktree (`build/` is ignored); it is never committed
  and contains only Ghidra's output. The printed excerpts remain game data: do not copy them
  into the repository beyond what evidence requires.
- A query still locks the project while it runs; for parallelism, keep one copy of
  `re/ghidra` per query and `DQ9_GHIDRA_PROJECT`, the cache changes nothing there.

## Memory tracing: `DQIX_WATCH` from DQIX Enhanced

[DQIX Enhanced](https://github.com/sackchief/dqix-enhanced) (GPL-3.0, v33, commit
`86ff9b1`) is a static recompilation of the European code. It is an **external tool**: it
may be run to observe the game, never copied or linked into the Rust crates. It has **no
prebuilt binary**; building from the ROM is mandatory (MSYS2 UCRT64, 10 to 20 min the first
time, ~3 GB):

```sh
./tools/build-game.sh /c/path/YDQP.nds   # game/dqix.exe, game/data/code, game/dqixcore.dll
```

Its headless mode creates no window and logs ARM9 writes to `stderr`, which makes it the
memory tracer for flags whose writer is not yet known:

```powershell
$env:DQIX_NOWINDOW   = "1"
$env:DQIX_NO_SETTINGS = "1"
$env:SDL_AUDIODRIVER = "dummy"
$env:DQIX_RTC        = "1760000000"       # fixed clock, reproducible
$env:DQIX_INPUT_FILE = "build/watch/inputs.txt"
$env:DQIX_RAMDUMP    = "build/watch/ram,12000,12100"
$env:DQIX_WATCH      = "02108ADC"         # a single ARM9 word, 4-byte aligned
$env:DQIX_WATCHREGS  = "1"
$env:DQIX_TRACEN     = "64"
.\game\dqix.exe <ROM> game\data\code 12201 1 build\watch\eval.sav 2> build\watch\watch.log
```

Each write produces `[f<frame> l<vblank>] watch: write32 <address> = <value> (lr <lr>)`,
followed by `r0..r12` with `DQIX_WATCHREGS`, then the last ARM9 functions entered (names
with `-DRECOMP_TRACE`). `DQIX_RAMDUMP` writes raw 4 MiB images at the requested frames,
readable by `dq9re state --ram` (`melonds-state.md`). Limits: a single watched word per run,
no PC or full stack, no value before the write. The full reasoning and the code paths (v33,
`runtime/mem.c` l. 157-188, `runtime/io.c` l. 8-19) are in the local report
`build/eval-dqix-enhanced/RAPPORT-watch-drapeaux.md`; as of November 6, 2026, the units
`mem.c`, `dispatch.c` and `frontend_none.c` compile with MinGW-W64, but the full link with
the ROM remains to be run.

## Comparing two runs: `scripts/compare-runs.ps1`

The runtime (`dq9-app --checkpoints`) and the libretro harness write the same JSONL: one
object per point, with `map`, `track`, `tracks` (chapter, step, sub-step and their flags),
`flags`, `quests`, `daytime`, `hero` and a free `kind`. The two runs do not share a time
base: melonDS advances at real-time clock and the runtime compresses waits. The script
therefore aligns by **story point** (`map:chapter.step.substep`) and by `kind`, not by
frame number.

```powershell
powershell -ExecutionPolicy Bypass -File scripts/compare-runs.ps1 `
    -Original build/oracle-host/checkpoints.jsonl `
    -Runtime  build/oracle/runtime.jsonl -Limit 100
```

Alignment rules (fixed on November 7, 2026; the batch is under validation, the `main`
script before this batch reused runtime points and exited 0 on zero alignment):

- a runtime checkpoint is used **only once**: two original checkpoints with the same key
  cannot be "proven" by the same runtime point;
- same `kind` first; sole exception, an original `after` (captured after player control)
  may pair with the runtime `control`;
- a `kind` with no counterpart (the `f012625` movement samples of a route run, for example)
  stays **unpaired**: comparing it to a `control` of the same step would compare two
  different instants;
- `aligned 0` is never a success: the script prints `NO PARITY` and exits with 1.

The output gives the number of pairs and the number of **distinct** runtime checkpoints
used, then the unpaired ones. Exit codes: `0` all aligned pairs are identical and at least
one exists; `1` a difference or no pair; `2` unreadable input or non-JSON line. A difference
does not change the code (it stays 1, it no longer equals the number of differences). A
`daytime` or a `hero` present on only one side fails instead of being ignored when the
comparison requests it (`-HeroTolerance`).

Cases measured on the November 6, 2026 evidence (throwaway pairs under
`build/v01-20261107/parity/throwaway/`):

| Input | Before | After |
|---|---|---|
| disjoint keys | `aligned 0 ... OK` (code 0) | `NO PARITY` (code 1) |
| 2 identical originals, 1 runtime | `aligned 2 ... OK` (1 runtime reused) | `aligned 1 ... with 1 distinct`, 1 unpaired |
| 2 distinct originals, 2 distinct runtime | difference reported (the first runtime was reused) | `aligned 2 ... with 2 distinct`, OK |
| `oracle-host` (2) vs fresh runtime first control (19) | `aligned 2`, code 2 | `aligned 1`, 1 unpaired, code 1, only difference `4135` |
| `route1` (62 samples) vs fresh runtime | `aligned 62` against a single `control`, code 62 | `NO PARITY`, code 1 |

`route1-checkpoints.jsonl` is a movement sampling (one point every 120 frames), not a
sequence of story points: it must not be counted as 62 pieces of evidence.

## Comparing a melonDS state to a point: `scripts/oracle-compare.ps1`

This strict comparator takes **one** melonDS state and **one** runtime point, either a JSON
object (`-RuntimeJson`, a single line, not a JSONL), or the `--auto` text report (`-Report`
with `-TrackIndex`). It compares map, current track, progress and flags of the five tracks,
global flags, quests and `daytime`.

```powershell
target/release/dq9re.exe state build/orca/oracle/bat6.ml1 --json
# then, with the last line of --checkpoints alone in a file:
powershell -ExecutionPolicy Bypass -File scripts/oracle-compare.ps1 `
    -State build/orca/oracle/bat6.ml1 `
    -RuntimeJson build/v01-20261107/parity/runtime-first-control-object.json `
    -Dq9re target/release/dq9re.exe
```

At first player control in the Observatory (`bat6.ml1`, vblank 26379, map 4105, 1.1.1):

```text
checkpoint: vblank 26379, map 4105, track 0 1.1.1
runtime: map 4105, tracks 5, global flags 17
DIFF global flags only in melonDS: 4212
```

Only the random loot of battle 26 differs: `4212` (slimedrop) in `bat6.ml1`, `4135`
(medicinal herb) in `build/oracle-host/checkpoints.jsonl`. It is not an initialization
failure and it is neither forced nor masked. Since November 7, 2026, a runtime object
without a `daytime` or `quests` field produces an explicit difference (an absent field is
not an empty value), and an out-of-bounds melonDS track index is rejected. The script exits
with 0 or 1, no longer with the number of differences.

**Yaw convention**: `dq9re state --json` writes the game's raw angle (`Object3D+0x54`,
`/4096`), whereas `dq9-app --checkpoints` writes the application yaw. The two differ by
`π`: at first player control, `4.860` raw and `-1.718` application, with
`π - 4.860 = -1.718`. Positions are identical; only the `yaw` field is not in the same
convention. `compare-runs.ps1` only compares `x`, `y`, `z` (`-HeroTolerance`), so it is not
affected; a yaw comparison will have to convert one of the two.

## Automated parity: `scripts/parity.ps1`

Parity evidence is no longer prose: each proven route is a **reference** replayed on the
headless runtime and compared to the original by `compare-runs.ps1`.

```powershell
powershell -ExecutionPolicy Bypass -File scripts/parity.ps1
powershell -ExecutionPolicy Bypass -File scripts/parity.ps1 -References <file.json> -Rom <rom.nds>
```

By default, `-References` is `build/evidence/parity/references.json` (local, ignored: it
designates original checkpoints, game data) and the ROM follows the `crates/testrom` lookup
(`DQ9_ROM`, otherwise the only `*.nds` in `rom/`, otherwise in the root). The script:

1. checks each file (runtime inputs, original checkpoints) against its sha256 **before**
   use: missing file or different hash = reference failure;
2. builds `dq9-app` in release only once;
3. replays each input set (`--rom … <args> --headless --replay <inputs> --checkpoints
   <output>`), only once per inputs + options pair;
4. removes each accepted global flag from the copy of the declared side, then compares via
   `compare-runs.ps1` (the reference's `-HeroTolerance`, `-Limit 100`).

It only writes under `build/parity/`: `run<N>-checkpoints.jsonl` and the `dq9-app` logs, and
`<reference>/original.jsonl` / `runtime.jsonl` (the compared copies); cargo writes to its
target directory. Output: one `ok` or `FAILED` line per reference, then its discrepancies
(`DIFF` lines from `compare-runs.ps1`, hash, missing file), and a summary. Code 0 if all
references pass, 1 otherwise.

Stricter than `compare-runs.ps1` alone: an **unpaired** original checkpoint fails the
reference (it would prove less than it claims), and an accepted discrepancy **absent** from
its side is stale and fails too (remove it from the reference).

### `references.json` format

```json
{
  "version": 1,
  "references": [
    {
      "name": "control-1.1.2",
      "description": "Free control after 1170 in X01M01 (4101), story 1.1.2.",
      "inputs":   { "path": "inputs/combined-final-inputs.jsonl", "sha256": "5394e04e…", "source": "…" },
      "original": { "path": "original/control-1.1.2.jsonl", "sha256": "22554295…", "source": "…" },
      "args": ["--new-game", "--fight", "--seed", "7", "--mute"],
      "heroTolerance": 0.01,
      "accepted": [
        { "flag": 4135, "only": "original", "reason": "random loot of battle 26…" }
      ]
    }
  ]
}
```

- `name`: `[A-Za-z0-9._-]+`, unique (name of the output folder).
- `inputs`: runtime `--trace-inputs` file; `original`: original JSONL checkpoints (same
  format as `dq9re state --json`, with a `kind` that aligns with the runtime's, usually
  `control`). `path` is relative to the references file's folder; `sha256` full (64 hex);
  `source` describes provenance (free text, not read).
- `args`: `dq9-app` launch options; `--rom`, `--headless`, `--replay`, `--checkpoints`,
  `--auto`, `--pilot`, `--trace-inputs` are rejected there (the script sets them).
- `heroTolerance`: tolerated deviation on the hero's `x`/`y`/`z`; `0` or absent = not
  compared. Yaw is never compared (different conventions, above).
- `accepted`: accepted discrepancies, each **one** global flag present on only one side
  (`only`: `original` or `runtime`) with its mandatory justification `reason`. The flag is
  removed only from that side and only from global flags: any other difference fails, and so
  does the flag appearing on the other side. No other key is allowed (a typo is an error,
  not an ignored option).

### Current references (November 18, 2026)

Batch `build/evidence/parity/` (`manifest.json` via `scripts/evidence.ps1 -Batch parity`):

| File | sha256 | Provenance |
|---|---|---|
| `inputs/pilot-inputs.jsonl` | `5bb6bc99b049` | closed-loop pilot trace, 60,000 fixed steps, recorded on `f516d79` with `dq9-app --new-game --fight --seed 7 --headless --auto --pilot --mute --headless-steps 60000 --trace-inputs …` (`build/evidence/j4-parity-regress/`, batch `j4-parity-regress`); the pilot has control at step 13,785 (1.1.1) and 23,008 (1.1.2) |
| `original/first-control-1.1.1-male.jsonl` | `1fe8b98dfbc6` | `dq9re state --ram build/oracle-host/ram_male.bin --json` + `kind: control` (male libretro run, no loot) |
| `original/control-1.1.2.jsonl` | `2255429503fd` | `build/v01-20261107/oracle/control112-as-control.jsonl` = `control112-cp.jsonl` (`d357eb188e0b`) with `kind` renamed `control` |

- `first-control-1.1.1-male`: first player control (4105, 1.1.1), no accepted discrepancy.
- `control-1.1.2`: free control 1.1.2 (4101, VBlank 58392), accepted discrepancy `4135`
  (medicinal herb, random loot of battle 26 of the female run; the runtime plays the battle
  with `--fight --seed 7`, which draws no drop and sets no flag — a seed that drew the herb
  would fail the male reference, so the seed belongs to the reference:
  [`melonds-state.md`](melonds-state.md), [`item.md`](item.md)).
- Both references launch the runtime with `["--new-game", "--fight", "--seed", "7", "--mute"]`
  since batch `j4-parity-battles`, so battle 26 is the engine's fight ("Won after 4 rounds, 2
  experience, 4 gold, drops []"). Since `j4-parity-party` the checkpoints also carry each party
  member's level, HP/MP (current and max), experience and the gold (`dq9re state --json` reads
  them from the oracle RAM, the runtime writes them in `checkpoints_jsonl`; `compare-runs.ps1`
  compares them exactly). The fought run and the stand-in now differ on 611 of 615 lines, so
  parity tells a played battle from the stand-in. The original's own RNG drew another battle-26
  monster set (HP 16/20 vs 13, experience 7 vs 2, gold 13 vs 4), so the references carry three
  `accepted` party entries that **pin the runtime's exact value** (reason required; an entry
  that stops matching fails): a seed-7 fight is a stand-in for that draw, not a proof of it
  (`build/evidence/j4-parity-party/report.md`, `references.json` in the same folder).

**Why the inputs were re-recorded (batch `j4-parity-regress`).** The previous trace
(`inputs/combined-final-inputs.jsonl`, `5394e04ed1cb`, 40,432 steps) was an open-loop
`--trace-inputs` recording that mashed A every 20 frames and then walked; it was recorded
before native 560 (the wireless-session test) was implemented. That native gates event 1140's
entry 200: `0` plays the **guest** variant (`fade_both(16)`, 16 updates), `1` the
single-player NOFADE branch (two 1-update waits). With no session the original takes NOFADE,
so `2930280` made the runtime correct and 20 ticks faster, and the mashing trace then left the
hero at event 1130's post: the event re-fired 40 times, the run never left 1.1.1 and stalled
on a message no later frame could close (`build/evidence/j4-parity-regress/report.md`). The
new trace is recorded by the pilot itself (closed loop): it re-walks the route instead of
staying at a post, so a timeline change no longer strands it. `d068809`/`f516d79` (original
message pacing, `--text-speed`) moved the tick fields again; the same trace produced on that
code is byte-identical (`5bb6bc99b049`), so the pilot and the replay are deterministic.

Output (European ROM, `j4-parity-regress`; the pilot trace above, party fields since
`j4-parity-party`):

```text
ok      first-control-1.1.1-male  aligned 1/1 original checkpoint(s), runtime 173; accepted: party 0/hp -> 13, party 0/experience -> 2, party gold -> 4
ok      control-1.1.2  aligned 1/1 original checkpoint(s), runtime 173; accepted: flag 4135 original only, party 0/hp -> 13, party 0/experience -> 2, party gold -> 4
parity: 2 reference(s), 2 ok, 0 failed
```

Falsification: without the `4135` entry, `control-1.1.2` fails on
`DIFF 4101:1.1.2 control global flags: original [… 4135 …], runtime […]`; an altered
original fails on the hash, then, hash updated, on
`DIFF 4101:1.1.2 control track 0 step flags: original [1,2,3], runtime [1,2,3,4]`. With the
fought run the last check was repeated the other way: flag `4414` changed to `4413` in the
1.1.1 original (hash updated) fails on
`DIFF 4105:1.1.1 control global flags: original [… 4410,4413], runtime [… 4410,4414]`, and the
canonical references pass again (`build/evidence/j4-parity-battles/`).

Missing data, not fabricated: no original checkpoint exists beyond 1.1.2 (Yggdrasil 1.2.1,
Angel Falls, village tasks, 1.4.1); these points remain without a reference.
`combined/full-inputs.jsonl`, cited as evidence of the native route, no longer goes through
1.1.2 on `5b32cf1` (25 checkpoints, no 1.1.2 control): only `final-inputs.jsonl` serves as
a reference. The female first-control run (`build/oracle-host/checkpoints.jsonl`) is not
reused: its second `after` point has no second runtime control to pair with and its only
discrepancy (`4135`) is already covered at 1.1.2.

### Adding a reference

**Rule**: every new route proven against the original becomes a reference in this file or a
`real_rom` test, never only prose in the roadmap or the docs.

1. Replay or produce the runtime inputs (`--trace-inputs`) and the original checkpoints
   (libretro harness + `dq9re state --json`) at the same story point, with a `kind` that
   aligns (`control` for player control).
2. Copy both files under `build/evidence/parity/` (`inputs/`, `original/`), without
   modifying their content; note any transformation (`kind` renaming) in `source`.
3. Add the entry with the sha256 (`Get-FileHash -Algorithm SHA256`); an accepted
   discrepancy requires an established and documented cause, never a flag forced to pass.
4. Run `scripts/parity.ps1` (all `ok`), then `scripts/evidence.ps1 -Batch parity` for the
   manifest; cite the files with the first 12 characters of their sha256.

## Movement at equal frame count

The field updates at 30 Hz; `App::run_steps` now runs the field (`Hero::step(..., 2)`,
`Field::step`, gait) every other VBlank and holds the pose on the intermediate frame
([`movement.md`](movement.md#what-is-ported)). `--walk` goes through `run_steps` and thus
follows this cadence. The measurements in this section date from the 60 Hz application
(`ticks = 1`): they keep their historical comparison value, but the conclusion has changed
and strict equality is now verified by a native test on the real ROM
(`field_cadence_holds_the_pose_and_matches_the_original_every_vblank`, `crates/dq9-app/src/app/tests.rs`).
Comparing two engines at the same frame requires starting from the **same state**: same
position, same speed (stopped) and **same orientation**.

First attempt, from first player control without aligning orientation
(`build/v01-20261107/parity/movement-up/`): original `core23050.bin` (vblank 23033) with
`up` held, RAM captured every frame; runtime with `--start 0.66,-3.61` and 120 one-frame
`-z` segments. Movement over two frames is identical within 0.001 on 47 of the 51
intervals from frame 20 to 120 (maximum deviation 0.016 at slope breaks; stable step 0.192
unit = 786 in fixed-point), but at frame 120 the original is at `z = -13.565` and the
runtime at `z = -13.495`. This deviation came from the start: `--walk` has no yaw option and
places the hero facing `+z` (raw angle 0) whereas the original faces 4.860; the initial
rotation and the acceleration did not end at the same moment. This measurement therefore
did not prove a cadence defect.

Second experiment, identical orientation
(`build/v01-20261107/parity/movement-facing/`):

```powershell
# original: turn to raw angle 0 (down), stop, then hold up at frame 70
python scripts/melondsds_host.py --rom <ROM> `
    --core tools/build/melondsds_libretro.dll `
    --state-in build/oracle-host/core23050.bin `
    --input build/v01-20261107/parity/movement-facing/prep.jsonl --frames 191 `
    --checkpoints build/v01-20261107/parity/movement-facing/original-prep.jsonl `
    --checkpoint-every 1 --dq9re target/release/dq9re.exe

$S = (1..120 | ForEach-Object { '-z:0.0166667' }) -join ','
target/release/dq9-app.exe --rom <ROM> --map 4105 --start 1.756,-3.041 `
    --walk $S --mute
```

The original stops at `(1.756, -0.250, -3.041)`, raw angle 0, zero speed at frame 70;
`--start 1.756,-3.041` sets exactly the same state (raw angle 0, zero speed). Result at the
same frame, over 120 frames of `up`:

- the trajectory is the same: `x` identical, `y` within 0.003, `z` within 0.003 at frames
  50, 100 and 120; the hero stops at the same boundary `z = -11.299`;
- while walking, the deviation follows the 30/60 Hz phase: the original only moves every
  other frame, the application advances every frame. The maximum deviation is 0.191, exactly
  one 30 Hz step (786/4096 = 0.192), and it vanishes as soon as both positions are blocked
  at the same wall. No cumulative drift;
- on even frames (two 60 Hz steps = one 30 Hz update), the deviation stays under 0.10, the
  difference coming from collision rounding on slopes.

Conclusion of the historical measurement: the 60 Hz application followed the original at the
30 Hz step, with no cumulative drift, but **strict equality at every VBlank was not
reached**: the application advanced every frame, the original holds its position every
other frame. The measured deviation was bounded by one field step (0.191 maximum, 0.097 on
even frames, 0.003 when stopped).

The v0.1 criterion "movement at controlled frame count" is now **closed for this segment**:
the native test on the real ROM replays exactly the starting state above
(`(1.756; −3.041)`, raw angle 0, speed 0) and checks at every VBlank the exact raw angles 0,
1608, 3216, …, 12868, the fx `z` values of the original capture (tolerance 2), the
byte-for-byte hold on even frames and the camera that keeps following the held pose. The
phase is the one from the review: the first VBlank only reads the pad, the first movement is
at the third field step (VBlank 5), the U-turn settles at VBlank 19. The cadence of
`Field::step` (doors) remains **[hypothesis]** — 4 calls at 30 Hz = 8 VBlanks — until the
melonDS measurement described in [`movement.md`](movement.md) is done. No CLI setting was
added.

Limits: `--walk` cannot start from an arbitrary yaw, hence the original preparation above;
only first player control points have an original reference in the existing evidence;
orientation is compared after conversion (original raw angle, application yaw).

## REA (MCP) — PE on Windows, raw ARM on Linux/WSL2

REA is the OMP agent's reverse-engineering server. It was updated on December 13, 2026 from
`rea-agents` 6.8.0 to **7.1.0** (skill 63, 285 tools) and registered in `~/.omp/agent/mcp.json`
with `GHIDRA_INSTALL_DIR=<repo>/tools/ghidra` and `JAVA_HOME=<repo>/tools/jdk` — the Ghidra
12.2 + JDK 25 installed by `scripts/setup-re-tools.ps1`; `rea doctor --client omp` is healthy.
**Restart OMP after a registration change**; the running server stays the old version until then.

The **Windows Ghidra provider (P0) admits PE, DOS MZ and explicitly selected raw 6502 targets
only**: opening `build/rom/arm9.bin` or an overlay as `raw-binary` ARM is refused with
`target_format_unsupported`, and REA's existing-project mode (`REA_GHIDRA_PROJECT_PATH`) is
supported on Linux/macOS only. Raw ARM therefore needs REA on Linux/WSL2 (next section); what
works on this host and helps the project: the browser/CDP tools for the hosted Web build
(Playwright 1.66 is installed), artifact/evidence bundles, the reconstruction ledger/coverage
tools over that Evidence, and `rea guidance`/`guided-workflows`; `define-native-data-types` exists
for a provider that admits the target.

### Raw ARM on Linux/WSL2 (issue #44)

On WSL2 the Ghidra provider is the POSIX one and admits headerless ARM. Setup verified on
December 14, 2026: Ubuntu 26.04.1 LTS (WSL2, kernel 6.18.58.1-microsoft-standard-WSL2), Node
24.22.1, `rea-agents` 7.1.0, Ghidra 12.2 (`ghidra_12.2_PUBLIC_20261016.zip`, sha256
`2c2cd776db3c…` — the pin of `scripts/setup-re-tools.ps1`) and the distribution's full 64-bit
JDK 25 (`openjdk-25-jdk-headless`, 25.0.4.1; Ghidra 12.2 accepts it, so Temurin is not needed).
Versions and the healthy `rea doctor` provider block are in
`build/evidence/rea-wsl-raw-arm/versions.txt` (`7c08dc290ec3`).

````sh
sudo apt install openjdk-25-jdk-headless   # 25.0.4.1, already present here
curl -sSfL -o ghidra.zip https://github.com/NationalSecurityAgency/ghidra/releases/download/Ghidra_12.2_build/ghidra_12.2_PUBLIC_20261016.zip
sha256sum ghidra.zip                     # 2c2cd776db3c1f6a097ba418922378ac3649cadd5e844a6f5f088ae628a7be67
unzip ghidra.zip && mv ghidra_12.2_PUBLIC ~/re-tools/ghidra
npm install -g --prefix "$HOME/.local" rea-agents@7.1.0   # /usr/lib/node_modules is root-owned (EACCES)
export GHIDRA_INSTALL_DIR=$HOME/re-tools/ghidra JAVA_HOME=/usr/lib/jvm/java-25-openjdk-amd64
rea doctor                                # ghidra 12.2: headless, linux_x86_64 decompiler, JDK 25 accepted
````

npm blocks frida's install script (`allowScripts` policy), which the Ghidra provider does not use.

**Load address.** In raw mode `--entry-point` is also the load address of file offset 0
(`--base-address` exists only for the ARM M-profile variants), so it must be the address
`build/rom/layout.json` loads the image at:

| Image | Bytes | `--entry-point` | Note |
|---|---|---|---|
| `arm9.bin` | 1,000,984 | `0x02000000` | load address; the header entry `0x02000800` must **not** be given, it would shift every address by `0x800` |
| `overlays/ov_017.bin` | 314,688 | `0x0218B5A0` | `ram_addr`; its first function there is `SetGameResources` (`re/functions.txt`) |

With that base, `FUN_`/`DAT_` addresses land exactly on `re/functions.txt` and `re/symbols.txt`.

```sh
rea inspect  <extracted>/ov_017.bin --target-format raw-binary --architecture arm --entry-point 0x0218B5A0 --json
rea function <extracted>/ov_017.bin 0x21ba810 --target-format raw-binary --architecture arm --entry-point 0x0218B5A0 --json
rea decompile <extracted>/ov_017.bin 0x21ba810 --target-format raw-binary --architecture arm --entry-point 0x0218B5A0 --json
```

`inspect` on `ov_017.bin` returned 1,069 procedures and 144 strings in 22.8 s
(`build/evidence/rea-wsl-raw-arm/ov017-inspect.json`, `13f3ccd2e95e`); on `arm9.bin`, 4,788
procedures and 646 strings in 56.1 s (`arm9-inspect.json`, `5c2217969e81`). `function` returns the
complete dossier that `scripts/ghidra-query.ps1` answers piecemeal — body ranges, locals,
assembly, basic blocks, callees, callers, typed incoming/outgoing references, referenced
names/strings, recovered API and def-use value flow (`ov017-fn-talk_select.json`,
`4314f007f163`; `arm9-fn-gpc2.json`, `a1f1693ca1ee`).

**Same pseudocode as the repository project.** `0x021ba810` (`Talk_SelectLine`) and `0x020d91ec`
(`Gpc2_LoadIndex`) print the same statements from REA (`wsl-rea-021ba810.txt`,
`98b8bf4b6a99`; `wsl-rea-020d91ec.txt`, `63ab670c6434`) and from the Windows Ghidra project
(`windows-ghidra-021ba810.txt`, `3559ca749f61`; `windows-ghidra-020d91ec.txt`, `afd0b8765d31`);
only the names differ. A callee printed as `FUN_020750a0` is `re/functions.txt`'s
`func_02075090` at EU address `0x020750a0`: the suffix of those names is the USA address, not a
displacement of the raw import.

Limits, all observed:

- **No names from the repository.** A fresh import reads no symbol map and REA has no bulk-apply
  command. `annotate-native-function --name` and the MCP `set_addresses_names` rename in the
  session only (`effects: persists_after_close: false`); REA's checkpoint mode covers ELF/PE/Mach-O
  imports, not raw binaries.
- **Existing-project mode does not admit raw ARM.** With `REA_GHIDRA_PROJECT_PATH` a raw target is
  refused with "Existing-project mode supports native ELF/PE/Mach-O programs on POSIX …"
  (`rea-existing-project-raw.json`, `cb71e086a9aa`); without `--target-format` the same file is
  refused as an unsupported format (`rea-existing-project.json`, `7e7def793a88`).
- **The Windows project cannot be opened on Linux anyway.** `analyzeHeadless` aborts with
  `NotOwnerException: Project is owned by hiroc` (`windows-project-notowner.log`, `f561fcb7c78b`):
  a Ghidra project belongs to the account that created it; only archive and restore change the
  owner.
- **Language.** REA analyses raw ARM as `ARM:LE:32:v7` (its profile's `language_id`), not the DS's
  `ARM:LE:32:v5t`; no option pins it. The two functions above decompile identically, but
  Thumb-heavy code is where v7 (Thumb-2) decoding could differ from the repo's import.
- **Discovery is not exhaustive**: 4,788 ARM9 procedures for the 6,243 functions of
  `re/functions.txt`, 1,069 for the overlay's 1,194 — the repo's import seeds functions from the
  overlays' `sinit` tables (`NdsLayout.java`), REA uses Ghidra's default analyzers.
- **The ARM9 tail is code to REA**: `arm9.bin` is imported whole (block to `0x020F4618`), so the
  ITCM/DTCM payload appended after the 974,912-byte static module is disassembled as ARM9; the
  repo's `NdsLayout.java` trims it.
- **Cost**: each CLI invocation imports and analyzes the file again — 23 s for the overlay, 56 to
  64 s for the ARM9. `--snapshot <file>` caches query results (a repeated `inspect` 1.4 s instead
  of 32.8 s) but not a repeated `function` (23 s and 26 s on two identical runs). One MCP session
  pays the import once: `open_binary` 1.1 s, first `procedure_pseudo_code` 20.5 s, then
  `analyze_function` 47 ms and the repeated decompile 6 ms
  (`mcp-session-timings.txt`, `45375290a2bd`; CLI times in `timings.txt`, `a28959d91e0f`).

**Symbols strategy.** `re/symbols.txt` and `re/functions.txt` stay the source of truth, and the
scripts that apply them are plain Java, so they run on Linux: `analyzeHeadless …
-preScript NdsLayout.java layout.json`, then `-process arm9.bin -noanalysis
-postScript ApplyFunctions.java re/functions.txt -postScript ApplySymbols.java re/symbols.txt`
applied 14,778 function bounds and 1,055 symbols on this host, after which `Query.java decomp
0x020d91ec` prints `Gpc2_LoadIndex` (`ghidra-linux-import.log`, `761f7480b362`;
`ghidra-linux-symbols.log`, `386ddf337250`; `linux-project-020d91ec.txt`, `06b3545ac424`). That
project is the named analysis; REA cannot open it for raw ARM. In a REA session the names come
from those address maps by lookup, or are applied one at a time with `annotate-native-function`.
This host's OMP still registers the Windows REA; a WSL2 server is `wsl.exe -d Ubuntu -- env
GHIDRA_INSTALL_DIR=… JAVA_HOME=… /home/<user>/.local/bin/rea --mcp`, whose stdio server answered
the MCP `initialize` handshake as 7.1.0 (`mcp-initialize-wsl.json`, `cca1f6201b05`). Registering
it in `~/.omp/agent/mcp.json` needs an agent restart and was not done by this batch.

`capture_browser_scenario` was verified on December 13, 2026 against
`https://fablrc.github.io/dq9-rust/` with headless Edge (Chromium 159): it retains the screenshot,
DOM, console/page errors and network (`/`, `pkg/dq9-app.js`, `pkg/dq9_app_bg.wasm` all 200; the
only console error is the missing `/favicon.ico`, 404). Its actions are goto/click/fill/press/
select_option/wait and include **no file-input action**, so a ROM cannot be injected: the page
chrome can be checked this way, but playing in the browser still uses `web/session-driver.mjs`.
The capture is local Evidence (`build/rea-probe/hosted-page.png` here).
