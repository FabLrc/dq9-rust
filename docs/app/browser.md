# Running in a browser

## Hosted demo (GitHub Pages)

Open **https://fablrc.github.io/dq9-rust/?newgame=1**, choose your European ROM `YDQP01`:
the "New game" button becomes active as soon as the ROM is read, and the keyboard is given back to the game
without an extra click. Arrows: walk; Enter/Space: talk and advance messages;
Q/E: camera; M: sound. A DS save is optional.
Files are read locally: no ROM or save is sent to GitHub.
A computer with a keyboard and a recent browser with WebGPU or WebGL 2 are recommended.
Battles are interactive; standalone battle 26 has been played to victory in the browser
([Verification](verification.md)). Roaming monsters are visible and start fights; field-menu/facility
screens are still missing;
effects and battle motions are incomplete. The route mode and the pilot also run on the
hosted page (deployment `2e580a1`): a `battles=show` session there played the chapter 2 route
to event 2750 (§ "Route mode in the browser"). The page also records and replays a session
inside the browser (`?record=1`, `?play-record=1` or the "Play recording" field): § [Recording a human session](record.md).

The ROM/save fields and the selectors stay disabled during the download and
initialization of the engine. "New game" stays disabled until the bytes of
the ROM are queued for the game loop: the order ROM then new game is therefore
guaranteed, and the ROM field is disabled while it is being read (no concurrent reads). If
loading fails, the page shows an error instead of accepting a file it could
not read.

The keyboard returns to the canvas after choosing a file, a click on "New game",
a change of time of day or layout; clicking in the image also takes it back. Game
keys do not leave the canvas: outside the page's fields, selectors and buttons,
arrows, Space, Page Up/Down and Home/End do not scroll the page. A loss of
window focus (tab change, file dialog) releases held
keys: `web.rs` removes focus from the canvas, winit emits `Focused(false)` and `App` clears its
key set, so the hero does not keep walking. Errors (unreadable file,
ROM that is not `YDQP01`, missing graphics engine) are shown in red in `#status`;
a rejected ROM disables "New game" again.

Keyboard and screen readers (audit below): after a change of a setting **made with the keyboard** the
focus stays on the control (the keyboard returns to the canvas only for a mouse change); **Tab leaves
the canvas** for the page's controls, which is why the game's Tab camera-mode toggle is **native-only**
(§ [Announcements from Rust](#announcements-from-rust-web-announce-december-13-2026)); the
canvas is announced as an application named "Dragon Quest IX game screen", described by the keys and by
a text status of the game view (§ [Recording state and the canvas text](#recording-state-and-the-canvas-text-web-recording-a11y-december-14-2026)),
and shows a yellow outline when it has the focus from the keyboard; `web.rs` writes the hidden live
regions itself (a page message into `#announcer`, an error into `#alerter`, through
`window.dq9Announce`), so a message is announced as soon as the code that shows it calls the hook, and
the engine's status lines never are. The recording indicator is a glyph stream: it is `aria-hidden`,
and only a change of state reaches the polite `#recording-state` line, once.

The ROM and save fields are cleared as soon as a file is read: choosing the same
path again (same ROM after an error, same save after "New game") therefore triggers
a new `change` and replaces the current game. Without this the browser sends no
event and the file stays the one from the previous session.

The `.github/workflows/pages.yml` workflow builds the optimized wasm version on each push
to `main` that touches the web binary (`crates/**`, `Cargo.toml`, `Cargo.lock`,
`rust-toolchain*`) or the workflow itself, as well as on manual dispatch: a
documentation commit redeploys nothing. It installs the `wasm-bindgen-cli` version from `Cargo.lock`
and deploys only `index.html`, its `icon.svg` (the page's `<link rel="icon">`, so the browser
requests the icon and no `/favicon.ico`) and the JavaScript/WebAssembly bindings to GitHub Pages.
An allowlist checks the artifact before upload (only `index.html`, `icon.svg` and
`pkg/*.js`/`pkg/*.wasm`): any ROM, save, screenshot or other file fails the
job. Deployment is conditioned on `refs/heads/main`, so a manual dispatch on a
branch publishes nothing. The repository remains private; the site and the compiled program are public.
The relative path `./pkg/dq9-app.js` lets the page be served under `/dq9-rust/` without a custom
domain name. No game data enters the Pages artifact.

## Build and local server

```powershell
cargo build -p dq9-app --release --target wasm32-unknown-unknown
# Once: the wasm-bindgen-cli version must match Cargo.lock.
cargo install wasm-bindgen-cli --version 0.2.130 --locked --root tools/wasm-bindgen
tools/wasm-bindgen/bin/wasm-bindgen --target web --no-typescript `
    --out-dir crates/dq9-app/web/pkg target/wasm32-unknown-unknown/release/dq9-app.wasm
python -m http.server 8000 -d crates/dq9-app/web     # or any static file server
```

Open `http://localhost:8000/` (parameters `map`, `time` (name or 0 to 3), `clock`, `layout`
(`enhanced` (default), `enhanced-reactive`, `stacked`, `side` or `top`), `fx`/`nofx` (the
enhanced effects to switch on/off, § [Enhanced 16:9](screens.md#enhanced-169)), `screens` (`port` or `original`: where the field
and its message window are drawn, § [DS screens](screens.md)), `chapter`, `step`,
`substep`, `night=1`, `mute=1`, `newgame=1`, `seed`, `record` and `play-record` (§ [Recording a human session](record.md)), and the pilot session's `pilot`, `fight`, `route`, `speed`, `budget`,
`render`, `battles`: § "Route mode in the browser"), then choose the ROM and, optionally, a `.sav` save in the
page. Both files are read locally in the browser, never sent or hosted;
an explicit `map` takes precedence over the save's map. The "New game" button (or `?newgame=1`)
launches the prologue (§ [New game](new-game.md)); it stays disabled until the ROM is read and
the keyboard returns to the canvas afterwards. The page reports errors in red and names the
rejected file.
WebGPU when the browser offers it, otherwise WebGL 2. `crates/dq9-app/web/pkg/` is generated
(ignored by git).

## Route mode in the browser (`pilot=1`)

The pilot and the route mode run in the page: the same `App::auto_step` the native
`--headless --auto` loop calls (`app/auto.rs`), driven one animation frame at a time by
`app/auto/session.rs`. The step stays the 60 Hz fixed step; nothing reads the wall clock for
the game, so a session is deterministic from the ROM, the seed and the options.

| Parameter | Effect |
|---|---|
| `newgame=1` | the new game starts when the ROM is read (else click "New game") |
| `pilot=1` | the autopilot plays the new game (`--pilot`); implied by `route` |
| `route=2750` | route mode (`--route 2750`): roaming on, grind, inn and herbs; stops when the event ends; implies `fight` |
| `fight=1` | the engine plays the battles that a native headless run settles (`--fight`); without it they are the J4 stand-in |
| `seed=7` | the world's generators (`--seed`) |
| `speed=N` | `N` fixed steps per animation frame; real time (60 steps/s) without it |
| `budget=40` | wall milliseconds after which a frame stops running steps (default 40; checked every 32 steps): it bounds a frame, never changes what the run does |
| `render=0` | no frame is drawn; the logic and the checkpoints run unchanged |
| `battles=show` | presents battles (transition, scene, windows; the confirm key is held, the policy of `Fight::play_out`) instead of settling them in the step that starts them, which is the native headless behaviour and the default of a session |
| `mute=1` | no sound device |

What the page offers: `#session` shows `session: <game seconds> (<steps>), map, story, level,
HP, gold, fights` every 10 s of game time, the console carries the engine's status lines,
and the run ends on `stopped: event 2750 ended (route reached) after … s of game time`
in both. `window.dq9_session` holds `line`, `tick`, `seconds`, `wall`, `event`, `attempts` (the
set battles with the level they were fought at), `checkpoints` (the JSONL lines of the native
`--checkpoints`, from the same `capture_checkpoint`), `done`, `stop` and `report` (the journal
and the final state, as `--headless --auto` prints it).

```powershell
# Builds the release bundle (as pages.yml does), serves it locally, drives Edge/Chrome over the
# DevTools protocol (web/session-driver.mjs, Node 22+, no npm package), chooses the ROM through
# the page's <input type=file> and records console.log, progress.log, checkpoints.jsonl,
# report.txt, shots/*.png and result.json under -Out:
powershell -File scripts/web-session.ps1 -Out build/evidence/j4-web-pilot/run-instant `
    -Query 'newgame=1&pilot=1&fight=1&route=2750&seed=7&mute=1&speed=60'
# The first differing checkpoint against a native run:
node web/compare-checkpoints.mjs native-checkpoints.jsonl build/evidence/j4-web-pilot/run-instant/checkpoints.jsonl
# The same session on a page served elsewhere (here the hosted Pages deployment): nothing is
# built or served locally, -Query becomes that page's query string.
powershell -File scripts/web-session.ps1 -Out build/evidence/j4-web-show/hosted-show `
    -Url https://fablrc.github.io/dq9-rust/ `
    -Query 'newgame=1&pilot=1&fight=1&route=2750&seed=7&mute=1&speed=60&battles=show'
```

Settling versus showing. A default session settles a battle inside the step that starts it, as
the native headless run does, so the browser's timeline is the native one tick for tick and the
checkpoints can be compared. `battles=show` plays the battles on screen: they take fixed steps
(transition 35, fight, leave 45), so the game's clock, the parity of its 30 Hz field step and
the pilot's key presses no longer line up with the native run: its checkpoints are compared by
state (story, flags, maps, events), never by tick (below). In both modes the route reads a
roamer's fight when it is settled (`route_observe` is skipped while a battle is shown).
A headless `App` can present its battles too: a session decides on its own
(`App::battles_instant`), so `set_session` with `show_battles: true` on `App::new_headless`
runs the Web's shown route natively, which is how the `battles=show` stop below was reproduced.

**Run on `FabLrc/j4-web-pilot`** (Edge 157, wasm release bundle, European ROM chosen through the
page's file input, `newgame=1&pilot=1&fight=1&route=2750&seed=7&mute=1&speed=60`, rendered, one
continuous session, 1859 s of wall time): `stopped: event 2750 ended (route reached) after 3057.2 s
of game time`, 183,429 fixed steps, story 2.6.5, Lv 8, 115 roamer fights won, 2 lost; the
Hexagoon (set battle 2) lost at Lv 4, 5, 6 and 7, won at Lv 8 in 7 rounds. **The 972 checkpoints
are byte-identical to the native acceptance run** (`cmp` on `accept-2750-checkpoints.jsonl`,
`a0d6200bb7b8`), and the report matches `accept-2750.out` line for line up to the native-only
"last fight" log. The wasm runtime therefore reproduces the native float and RNG sequence for
the whole route. The page made 3,000 to 5,000 fixed steps per second in scenes and 30 to 900
(about 100 on average) while the pilot probes a map's walkable grid. The only console error is
the browser's `favicon.ico` 404. Evidence: `build/evidence/j4-web-pilot/run-instant/` (`console.log`
`a566bf824b31`, `checkpoints.jsonl` `a0d6200bb7b8`, `report.txt` `f126e4558642`, `result.json`,
13 screenshots). The screenshots are taken by the driver at the first poll (1 s of wall time)
after the milestone, so they show the field some game seconds later (each carries its session
line in `result.json`); in this default mode a battle is settled in the step that starts it and
is never on screen.

`battles=show` (`run-show/`, same query plus `battles=show`, 1753 s of wall time) played the
battles on screen but stopped at 2489.2 s with `free control on map 1107 (story 2.4.5)`, Lv 4,
before any attempt on the Hexagoon. The pilot had entered `D01M05` (7105) at 2174 s and 2313 s
and walked back out 0.45 s later without talking to NPC 203, whose talk starts events 2535 and
22510 and the Hexagoon in the native run; it then circled the Angel Falls rooms, found nothing
left to try at 1107 and stopped (`Stop::Control`).

**Cause (`j4-show-battles`).** Reproduced natively with the same options (the headless session
above, on `ca074aa`): 817 checkpoints like the Web's, the last on map 1107, the same stop. The
shown and the instant runs have the same state sequence (maps, events, story, flags) for 715
checkpoints; they differ in the step counts (the first checkpoint, event 21507's end, is 110
steps later: the transition; the battle settles 1,386 steps after it) and, from checkpoint 715,
in a roamer fight: the instant pilot is wiped out in `D01M04` at about 1980 s, the shown one is
not and reaches 7105 (3 levels, hurt). A `DQ9_PILOT_DEBUG` line per `pursue` (not kept) showed
at that arrival `blocked false resume None`, no offer line, and `route_pursue` returning true
(`native-show2.err`, `369d27b8d2b3`): only `route_heal` can do that with no bar and no resume
room. The walk goes to the shop (herbs; no inn from 2.1 to 2.6): `route_visit` →
`route_travel` → `walk_back` → `start_exit`, which books `left` and `tried_exits` for every room
it leaves **at the story's digest**, with no memory of where the story was; the route mode
keeps that memory only after a fall (`Route::resume`, `route_observe`). After the herb (log: `talks
to the keeper of the Shop (NPC 19) ... HP [(3, 34)]`) the pilot walks the Angel Falls rooms
until `Stop::Control` and never goes back to `D01` (**[inference]** from the books: `bot.graph`
holds only the rooms of the current family, and `1100 → 20001` is already in `left` at this
digest, so `next_foreign_hop` finds nothing; the fix below removes the symptom, which is the
falsification that counts). The instant run never meets it: its party was whole on arrival at
7105, and its heals started with `resume` already set by a fall. Nothing in the game's state,
the battle engine or the presentation barriers was wrong; the defect is the pilot's.

**Fix.** `route_visit` sets `Route::resume` to the room the trip started from when it is not a
field and no resume room is set (`route.rs`); `route_resume` then walks the pilot back after the
herb and forgets that room's books, as it does after a fall. Regression tests:
`a_heal_trip_from_the_story_room_resumes_there_after_the_herb` (hurt party at 7105: the trip
sets the resume room, and at 7105 healed the pilot walks to NPC 203; it fails without the fix)
and `a_shown_battle_leaves_the_game_in_the_state_an_instant_one_does` (battle 26 shown and
settled leave the same party, story, flags and map).

**Result** (native, same ROM, `--new-game --fight --seed 7`, `build/evidence/j4-show-battles/`):
the instant run's 972 checkpoints are byte-identical before and after the fix (`135ddaa29dd9`:
the fix changes nothing where `resume` was already set, so the acceptance timeline stands: story
2.6.5, 182,129 steps). The shown run (`fixed2-show-checkpoints.jsonl`, `a7e4fa191432`) now plays
the Hexagoon (NPC 203 talked to four times against five, the set battle lost at Lv 5, 6 and 7,
won at Lv 8) and `stopped: event 2750 ended (route reached)` after 4,166.5 s of game time
(249,990 steps); its 971 checkpoints hold the same 21 story progress steps in the same order as
the instant run's 972, and the same events in the same order but for one fewer attempt at event
22510 (the pilot was stronger when it came: three lost attempts against four). A shown session
is therefore **not tick-comparable** with the instant one: the pilot's draws and the roamers'
fights differ from the first roamer contact on (**[hypothesis]**: the 110 steps of the first
transition move the field's 30 Hz parity and the roamer timers; unfalsified, since the world's
generators are shared by the battles and the roamers and the checkpoints do not carry them),
but it plays the same story.

**Hosted page (`j4-web-show`, November 17, 2026).** The same route was run once, with
`battles=show`, on the page GitHub Pages publishes (`scripts/web-session.ps1 -Url`,
`https://fablrc.github.io/dq9-rust/`): deployment `44132801037` of `2e580a1` (main's HEAD
`b11a38f` at the time is a documentation commit, which redeploys nothing), Edge
157.0.4341.60, the European ROM chosen through the page's file input, rendered, one
continuous session, 1026 s of wall time. It ended `stopped: event 2750 ended (route reached)
after 4166.5 s of game time`, 249,989 fixed steps, story 2.6.5, Lv 8, 116 roamer fights won
and 2 lost; the Hexagoon was lost at Lv 5, 6 and 7 (6, 4 and 5 rounds) and won at Lv 8 in 7
rounds (175 experience, 100 gold, HP 8/53 left), the same attempts as the native shown run. Its
971 checkpoints carry the same **state** as the native shown reference
(`build/evidence/j4-show-battles/fixed2-show-checkpoints.jsonl`, `a7e4fa191432`) at every one
of them: the same 21 story progress steps in the same order, the same events in the same
order, the same five set battles at the same levels, the same final flags, map, level and
gold. 915 lines are byte-identical; the other 56 are the `map` checkpoints of the walk that
follows each lost attempt (#776–841) and differ in `tick`/`vblank`/`seconds` alone, by +2
fixed steps, the next `event_start` realigning the clock: the shown battles' presentation
shifts the field by two steps locally, not the state. The driver captured a shown fight with
its message and HP/MP windows (`shots/02-battle-scene.png`, battle 26) and the Hexagoon with
its windows (`shots/09-hexagoon-scene-1.png`); the screenshots of the later attempts caught
the field, a frame before the scene was presented. The only console error is the browser's
`favicon.ico` 404. Evidence: `build/evidence/j4-web-show/hosted-show/` (`console.log`
`8d4c8d40b2bf`, `checkpoints.jsonl` `1e7f03b18fb6`, `report.txt` `f68b76e6377f`, 26
screenshots), the deployment and the served bundle in `build/evidence/j4-web-show/deploy.txt`
(`pkg/dq9-app_bg.wasm` `8962228cc9aa`).

The same page, same session, was then run in the default instant mode (1083 s of wall time):
`stopped: event 2750 ended (route reached) after 3035.5 s of game time`, 182,129 fixed steps,
story 2.6.5, Lv 8 (HP 36/53, MP 17/19, gold 648), 115 roamer fights won and 2 lost; the
Hexagoon lost at Lv 4, 5, 6 and 7 and won at Lv 8 — the native instant run's stop line and
story (`fixed-instant-checkpoints.jsonl`, `135ddaa29dd9`). Its 972 checkpoints carry the same
state as that run at every one of them: 904 are byte-identical and the 68 others are the `map`
checkpoints of the walks that follow a battle (#697–744, #777–796), where `tick`/`vblank`/
`seconds` differ by two fixed steps in either direction (0.03 s) and the next `event_start`
realigns the clock; the cause is **[unknown]**, the state those checkpoints carry does not
differ. Evidence: `build/evidence/j4-web-show/hosted-instant/` (`console.log` `6e2b7e6c6a7a`,
`checkpoints.jsonl` `8ce4af30e497`, `report.txt` `bfc5f168dfd3`, 13 screenshots); the only
console error is again the `favicon.ico` 404.
Since the page links its own `crates/dq9-app/web/icon.svg` (an original mark, no game art; issue
#39), the artifact ships that file and the browser requests it instead of `/favicon.ico`.

## Title and New game on the hosted page (`j5-web-title`, December 13, 2026)

One pass on `https://fablrc.github.io/dq9-rust/` with the European ROM chosen through the page's
`<input type=file>` and a real mouse click on "New game" (`node scripts/web-title-pass.mjs --rom
<ROM> --out <dir>`: Edge 159.0.4402.55 over the DevTools protocol, WebGPU adapter present, cache
off). The Pages artifact was the latest successful deploy, of `100f9be` (December 13, 16:48 UTC);
`6c3c89e`, the commit this pass started from, only changes CI. The script writes the console,
every network request, the state of the controls at each step and full-page screenshots.

**What the page does** (the wasm module has no title screen and no creation screen, as
[title.md](title.md) and [character-creation.md](character-creation.md) say):

| Step | Observed |
|---|---|
| Loaded, no ROM (`shots/01`, `d8faa31dad24`) | "New game" disabled; ROM, save and selectors enabled; status `Choose your Dragon Quest IX ROM (.nds); a .sav save is optional. These files stay in this browser.`; the canvas is empty. WebGPU adapter available. |
| Click on the disabled "New game" | nothing happens (status and state unchanged). |
| ROM chosen | `#rom` is disabled while read (256 MiB, about 1 s); "New game" is enabled only after it, and the page **starts a field at once**: map 1100 `M01` (Angel Falls / Exterior), hero and one NPC, the party panel (`shots/02`, `104bf121baf2`). No title rows, no slot list, no creation page. The Time selector still read "night" while the HUD said Day (the selector was never pushed the phase: § [Time selector](#time-selector-web-time-select-december-13-2026)). |
| Click on "New game" | `New game: loading the prologue…`, `new game: story 1.1.1, first scene 21500`; the opening event 21500 runs on map 1112 (the starry sky with the narration lines, `shots/03`–`12`, e.g. `shots/07` `ad8b2cfec536`) with the default hero: **no name, sex, face or colour is asked**. |
| Enter pressed (360 times, 0.4 s apart, on the canvas) | event 21500 ends at 92 s of wall time, event 21507 runs and its swirl starts battle 26 (the tutorial fight, `shots/38`, `a31af050ed68`, the cruelcumber attacking), won in 4 rounds (5 experience, 9 gold); event 21520 then opens on map 20101 `F01M01` (Angel Falls Region, `shots/51`, `5c336b092b4b`: HP 8/20, 9 G). The pass stops there: it never takes control of the hero. |

**Console** (`run2/console.log`, `9581b6fadcb3`, 127 lines): no error, no exception, one
warning, `The ScriptProcessorNode is deprecated. Use AudioWorkletNode instead.`, raised by the
sound code of `pkg/dq9-app.js` when the ROM is read (not in the page's reach; the Rust audio
output uses that node). Everything else is the engine's own status lines, which the page also
copies into `#status` (the last line stays visible, even a battle-motion or `sound effect` line).
**Network** (`network.log`, `284fc3aca30d`): five requests, all 200 and all to
`fablrc.github.io/dq9-rust/` (the page, `pkg/dq9-app.js`, `pkg/dq9-app_bg.wasm`, `icon.svg` twice);
no 404, no CSP report, no request carrying the ROM, and nothing from another origin. No defect
in the page or its documented flow was found, so `index.html` is unchanged.

Evidence: `build/evidence/j5-web-title/run2/` (`console.log`, `network.log`, `states.jsonl`
`8b1c87816d79`, `result.json` `afbf9e533f67`, 51 screenshots, manifest in
`build/evidence/j5-web-title/manifest.json`). Differences from the native window: the native
window boots on the title and the creation screen when none of `--new-game`, `--save`, `--map`,
`--event` or `--battle` is given; the page always starts a field (or, from "New game" or
`?newgame=1`, the prologue with the default hero).

## Time selector (`web-time-select`, December 13, 2026)

**Defect** (issue #63): after the ROM is read, the page's Time selector read "night" while
the HUD said "Day".

**Cause.** `web.rs` set the selector's option once, at startup, from `?time=` (else 0,
night); that value is the input a session start takes. The phase the HUD draws is the app's
own (`App::day`, `hud::time_label`), and a map's entry clock commands move it
(`App::apply_event_lighting`, `App::sync_day_phase`); nothing wrote it back to the page, so
the selector kept an option the app never had. The wrong side was the page's selector, not
the field clock.

| Step | Selector | HUD (`#dq9[data-time]`) |
|---|---|---|
| ROM read, old page (`before/`) | `night` | `Day` |
| one ArrowDown on the selector, mirror only, no sync (`mirror-only/`) | `morning` | `Day` |
| after the fix (`after/`) | `day` | `Day` |

**Fix.** `web.rs::show_time_of_day` puts the phase the HUD draws on the page: it moves
`<select id=time>` to it and writes the HUD's own label to `#dq9`'s `data-time`.
`App::sync_time_select` (`app/daytime.rs`) compares the selector's live option with
`self.day.phase()` and calls it only when they differ and a map (hence a HUD) is up; one
call from `App::update`, so a phase an event or an inn moved reaches the page too. Reading
the selector's live value, not a cached push, also corrects a selection the game does not
take: the entry clock commands of a map pin its phase and `set_time` reloads that map, so a
change can be refused, and the selector must not keep it. The field's time-of-day behavior is
unchanged.

**Check.** `scripts/web-title-pass.mjs` records the selector (`time`) and the HUD mirror
(`hudTime`) in every `states.jsonl` line and asserts they agree after the ROM is read and
after a real `ArrowDown` on the selector; `result.json` carries `timeSelectOnLoad`,
`hudTimeOnLoad`, `timeSelectAfterChange`, `hudTimeAfterChange`, `timeAgreesOnLoad` and
`timeAgreesAfterChange`, and `ok` requires both. On the old page (mirror only, no sync) the
pass exits 1 with `night` against `Day`; after the fix it exits 0 with `day` against `Day`,
no console error and the same five same-origin requests (no new one).

```powershell
# Serve the page's directory on 127.0.0.1:8015 (debug wasm bundle as in § Build and local
# server), then drive Edge/Chrome through the DevTools protocol:
node scripts/web-title-pass.mjs --rom <ROM> --url http://127.0.0.1:8015/ `
    --out build/evidence/web-time-select/after
```

## Keyboard and accessibility audit (`web-accessibility`, December 13, 2026)

**Tool.** `node scripts/web-accessibility.mjs --out <dir> [--rom <ROM>]`: Edge 159.0.4402.55 over the
DevTools protocol (Node 22+, no npm package), the page served from `crates/dq9-app/web` on 127.0.0.1
with the debug wasm bundle (`cargo build -p dq9-app --target wasm32-unknown-unknown`, then
`wasm-bindgen` as above), so the real `web.rs` handlers run. Every key is a real key event
(`Input.dispatchKeyEvent`); the accessibility tree is Chromium's (`Accessibility.getFullAXTree`), the
data NVDA/JAWS read. "What a screen reader hears" is the script's composition of name, role and
state from that tree (**an emulation: no real NVDA or JAWS was run**). Chromium localises native
controls: the file inputs' "no file selected" text is French in the evidence. The script exits 1
when a check fails; with `--rom` the ROM is chosen through the page's own `<input type=file>`.
No request left the page's origin in either run.

**Focus order** (Tab, no ROM; with a ROM "New game" joins, as `web.rs` enables it): details summary
(help) > ROM > Save > Play recording > Time of day > Screens layout > the nine effect checkboxes
(FXAA ... glass panels) > Field screen assignment > New game > the game canvas. That is the visual
order. Disabled controls are skipped (the page enables them after the engine loads; New game
after the ROM is read). Space/Enter operate the file buttons, the checkboxes and New game;
arrows change the selects. Every control but the canvas showed the browser's default focus ring.

**Defects found** (`before/`: the unchanged page, 12 failed checks) **and fixed** (`after/`, 0):

| Defect | Before | Fix in `index.html` |
|---|---|---|
| Keyboard trap | on the canvas, Tab never moved the focus (`defaultPrevented` true): winit prevents the default of Tab (the game also reads it) | the page stops `Tab` before it reaches the canvas; Shift+Tab goes to New game |
| Canvas not exposed | role Canvas, no name, `outline: none`: nothing said or shown on focus | `role=application`, `aria-label`, a hidden key description, `canvas:focus-visible` outline (2 px yellow, inside the edge) |
| Focus stolen by the keyboard | every change of a select or checkbox (`focus_canvas`) sent the focus to the canvas: one ArrowDown in a select, one Space on a checkbox, and the keyboard user lost their place | a `change` listener after the handlers gives the focus back to the control when the last input was a key (a mouse change still hands the game the keyboard) |
| Messages never heard | `#status` was the live region, and the engine overwrites the player's message in the same task: "ROM read locally" and "New game: loading the prologue…" were replaced by "battle: world generators seeded…" before any announcement; the engine's lines (music, events, sound effects: 5 in one session) were announced instead | `#status` is plain visible text; a hidden `role=status` `#announcer` takes the page's own messages and a `role=alert` `#alerter` every error. `web-accessibility` matched the texts in the page; `web-announce` replaced that with the `window.dq9Announce(text, kind)` hook `web.rs` calls (below) |
| Ambiguous names | "Time", "Screens" (the layout) and "Field" (the screens assignment) | `aria-label` "Time of day", "Screens layout", "Field screen assignment": each contains its visible label |

**What a screen reader announces now** (`after/ax-outline-rom-read.txt`, `after/live-region.json`):
"ROM (.nds):, button" ... "Time of day, combo box, night", "Screens layout, combo box, Enhanced",
"FXAA, check box, checked", "Field screen assignment, combo box, 3D on top (port)", "New game, button",
"Dragon Quest IX game screen, application" with its description (the keys), and polite announcements
"Choose your Dragon Quest IX ROM (.nds); ...", "Reading <file> (256 MiB)...", "ROM read locally (256
MiB); it does not leave this browser.", "New game: loading the prologue..." (four in the session; the
five engine lines stay visible in `#status` and silent). Decorative: the `<details>` text is
content, not decoration; nothing needed `aria-hidden`.

**Open**. The
recording indicator's "●" and "▶" glyphs were read aloud (`#recording` is written by `web.rs`) and the
canvas had no text status of the play; both are addressed by issue #67
(§ [Recording state and the canvas text](#recording-state-and-the-canvas-text-web-recording-a11y-december-14-2026)).
The game's own menus and dialogue still have no text alternative: a screen reader user hears the page's
announcements and the game view's static description, not the play. A Tab-based camera toggle is gone
from the page (native keeps it, § "Announcements from Rust").

Evidence: `build/evidence/web-accessibility/{before,after}/` (`focus-order-rom.txt` `03ca6bc0c762` /
`c4cf95cd4b65`, `ax-outline-rom-read.txt` `fd1c9a13b7e0` / `0879eb566a8d`, `live-region.json`
`85631fc75df1` / `bfdf6b86583c`, `result.json` `ee57719d7374` / `2f8ac7cff15e`, focus screenshots
`before/shots/18-norom-tab18-dq9.png` `d8faa31dad24`, `after/shots/18-norom-tab18-dq9.png`
`e3dd0901e75a`; the manifest is `build/evidence/web-accessibility/manifest.json`).

## Announcements from Rust (`web-announce`, December 13, 2026)

**Defect** (issue #65). `web-accessibility` (`29e0958`) left two things open: the page recognised the
player's messages by matching `#status` text with a list of regular expressions in `index.html`, so a
new `announce` in `web.rs` stayed silent until its pattern was added; and Tab, kept by the page to leave
the canvas, no longer reached the game's developer camera-mode toggle.

**Fix.** `web.rs::speak(text, kind)` calls one page hook, `window.dq9Announce(text, kind)`, from the
three places that speak: `announce` (a page message, into the polite `#announcer`), `error` (a web-layer
error, into `role=alert #alerter`) and `status` when the engine error is one the page presents in plain
words (`player_text`'s `Notice`, also into `#alerter`). The engine's progress lines (`status` without a
`Notice`: music, events, sound effects, battle seeds) never call it, so the audit's twenty-four Enter
presses during the prologue produce no announcement. `index.html` holds no message list any more: the
hook clears the named region, writes a fresh text node 50 ms later (a repeated message is announced
again) and cancels a pending write, so a later message never loses to an earlier one's timer. `#status`
keeps its visible line and is not a live region. A page older than the binary (both ship together) has
no hook; `speak` then writes the region itself rather than stay silent.

**Tab.** The toggle stays on the native window only, and that is the documented resolution: Tab must
leave the canvas (winit prevents the default of every key it handles, the browser trap `web-accessibility`
fixed), the game reads Tab only for the developer camera modes (`app/input.rs`), and the page has no
control that reaches the camera. `web.rs` and the page's `#keys-help` say so; the intro paragraph now
reads "Tab leaves the game for the page's controls (the developer camera-mode toggle is native-only)".

**Checks added to `scripts/web-accessibility.mjs`.** `window.dq9Announce` is a function and `#status`
carries no `textContent` hook (the two checks that fail on the old page, `before/new-checks/`); the ROM
read and "New game" are announced **through `#announcer`** (the region is asserted, not just the text);
a file that is not the game (`not-a-dq9-rom.nds`, 34 bytes, written into the evidence directory) reaches
`#alerter` with `web.rs`'s own words, and `#status` shows the same text in the error style; no live
region receives the same text twice. The Time selector's probe now accepts the one refusal the page
documents: a map's entry clock commands pin the phase, so `App::sync_time_select` puts the selector back
on the HUD's phase (`#dq9[data-time]`), which the old check counted as a failure (`before/old-checks/`,
`2 -> 2` while the HUD said day).

**Run** (debug wasm bundle, Edge over the DevTools protocol, the European ROM through the page's file
input): `before/old-checks/` is the old page and old script (the old suite's only failure is the Time
refusal above), `before/new-checks/` the old page under the new checks (2 failures: the hook, the
`textContent` hook), `after/` the fixed page: **0 failures**, 5 same-origin requests, no console error,
and the composed "hears" lines carry `status "..."` with `StaticText "ROM read locally (256 MiB); it does
not leave this browser."` as its child (`after/ax-outline-rom-read.txt`). The live regions recorded over
the session (`after/live-region.json`): four `#announcer` messages ("Choose your Dragon Quest IX ROM
(.nds); …", "Reading …", "ROM read locally (256 MiB) …", "New game: loading the prologue…"), then the
junk file's "ROM read locally (0 MiB) …" and its `#alerter` "This file is not a European Dragon Quest IX
ROM (YDQP01)." — each once.

Evidence: `build/evidence/web-announce/{before/old-checks,before/new-checks,after}/` (`result.json`
`6e79a33d494a` / `e5470a29c562` / `2388d7cc40c1`, `live-region.json` `1dea6f167482` /
`fa8adc29c679`, `ax-outline-rom-read.txt` `c6a6bc511701`, `after/shots/44-not-a-rom.png`; the manifest is
`build/evidence/web-announce/manifest.json`).

## Recording state and the canvas text (`web-recording-a11y`, December 14, 2026)

**Defect** (issue #67). `web.rs::recording_ui` rewrites `#recording` once a second
("● recording · seed 7 · 42 steps", and "▶ replay · …" when a record is chosen): a screen reader
following the page meets a black circle, a triangle and a number that keeps changing, and the canvas —
the game view — carried a name and the keys but no text saying what the view is or where the page's
announcements go.

**Fix.** `#recording` is `aria-hidden`: the visible glyph line stays, the accessibility tree does not
carry it. A new polite `#recording-state` line takes one sentence per state change only — "Recording
this session: Save recording downloads it at any moment." and "Replaying a recorded session." — chosen
by a `MutationObserver` on `#recording` from the text `web.rs` already writes (the words `recording`
and `replay`, and the `hidden` attribute), so a running recording's step ticks change nothing and the
count never enters the message; the line is empty while no recording runs, and the indicator is hidden
when nothing records. The canvas keeps its name ("Dragon Quest IX game screen") and is now described by
the keys **and** the new hidden `#game-status`: "Game view: the field, menus, battles and messages are
drawn on this canvas. The page's own announcements (ROM read, new game, record saved) and its errors
are spoken through the regions in the header; the game's dialogue is not read aloud." No redesign: one
`aria-hidden` attribute, one span and one paragraph.

**Checks added to `scripts/web-accessibility.mjs`.** The canvas description carries the keys and the
game view's status; `#recording` is `aria-hidden`; five simulated step ticks ("● recording · seed 7 ·
10 steps" … "14 steps", the exact format `web.rs` writes) produce **one** `#recording-state` message
with no digit in it; the accessibility tree then carries that sentence and neither the glyphs nor a
step count; a replay ("▶ replay · seed 7 · 900 steps") is one state message; hiding the indicator
clears the line.

**Run** (release wasm bundle built from the branch, Edge over the DevTools protocol, the European ROM
through the page's file input): `before/` is the previous page (`before/old-page/index.html`) under the
new checks, **7 failures** (the game view status, `aria-hidden`, the tick stream, the exposed glyphs,
the state in the tree, the replay); `after/` is the fixed page, **0 failures**, 5 same-origin requests,
no console error. `after/live-region.json` records the two state messages once each, next to the five
`#announcer` messages and the junk file's `#alerter` one; `after/ax-outline-recording.txt` carries
`StaticText "Recording this session: Save recording downloads it at any moment."` and no glyph.

Evidence: `build/evidence/web-recording-a11y/{before,after}/` (`result.json` `eb1857494072` /
`dc50ee3ae850`, `live-region.json` `b9fa40fdeb6a`, `ax-outline-recording.txt` `554d23cad81c`,
`ax-outline-rom-read.txt` `d26feda1ee94`, `focus-order-rom.txt` `537621e745aa`, the previous page
`before/old-page/index.html` `f13f61ea6580`; the manifest is
`build/evidence/web-recording-a11y/manifest.json`).
