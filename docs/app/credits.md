# The end credits (staff roll)

The ending's credits: the roll of `data/evspt_lv5/staffroll.bin`, scrolled once and then standing,
entered when the story reaches its last scene. Data, timing and display are read from the ROM
(`crates/dq9-formats/src/staffroll.rs`, `crates/dq9-app/src/app/credits.rs`). The multi-agent
source facts (overlay numbering, timing formula, layout) are the wiki's `tools/wiki/Staff-Roll.md`
(git-ignored checkout), re-checked on the EU file and the corpus.

The roadmap names overlay 27 `sub_staffroll`; the roll's own code (the tagged-table runner,
the placement and the scroll) is in the corpus's **overlay 28** (`ov_028::021d98e0`,
`021d9208`, `021d942c`), whose name is not established and whose roadmap row now records it. Overlay 27
(`021d8c94`…) manages the ending scene's sixteen character actors (models, motions, slots), not
the text roll.

## The trigger

Winning the last scripted battle of 17.2 plays `ev29300`, which chains through `ev29301`…`ev29350`
and `ev29352`…`ev29373` (native 538, `EventTask_Update`; the mechanism is in
[`re/stb.md`](../re/stb.md) § "Prologue chaining"). `ev29350` calls native 811
(`ov_001::0216224c`), which pages the roll in and starts its clock (`ov_028::021d96bc`); `ev29373`
calls 812 (`0216227c`) at **268,550 ms**, which stops it and brings the display back
([`re/stb-natives.md`](../re/stb-natives.md) § 811/812/838, `docs/re/stb.md`).

The port enters the roll when the scenario starts `ev29350`
(`dq9_core::scenario::CREDITS_EVENT`, `starts_credits`). The cutscene layer does not surface
native 811 — it stays an unimplemented native — so the script's card section before the call is
not replayed; the roll's own data and timing are the original's. **Limit:** the roll starts at
the event rather than after the five cards (`chara_sub/horii.pac` … `fujisawa.pac`, natives 820,
and the five `<CEN>` messages of `ev29350_en.bin`) which are not drawn.

## `staffroll.bin`

`data/evspt_lv5/staffroll.bin`, 17,104 bytes on the EU cartridge: the generic tagged-data
container ([`re/table.md`](../re/table.md)) run as a script (`ov_028::021d98e0`,
`Tbl_SetHandlers`). Header: 472 records, string pool at `0x24e0` (7,651 bytes, 462 strings).
The three handlers build the roll object:

| tag | handler | values | does |
|---|---|---|---|
| `0x66` | `021d9898` | speed (float) | pixels per 60 Hz frame |
| `0x64` | `021d97b0` | count | lines the roll has room for (`021d999c` drops the rest) |
| `0x65` | `021d97d8` | group, flags, gap, text | one line, while there is room |

EU values: speed **0.86**, room **470**, **470 lines in 424 groups**, the first
"SQUARE ENIX CO., LTD.", the last "Shuhei Yamaguchi". A line's flags: bits 0–3 the **size**
(12 the message font, else the small one), bits 4–5 the **alignment** (0 at x 0, 1 centred, 2
ending at x 120, 3 starting at x 136), bits 7–10 the **colour** (5 for the 125 headings, 15 for
the 345 names; no other bit is set). A line of its predecessor's group is drawn at once at the
same height; each new group starts `gap` pixels under the previous top (209 between companies,
37 between roles, 23 under a heading, 13 between names). The last line's top is **13,650 px**.

## Timing and end

`021d9208` scrolls by `ffix(2 × (d × speed × 0.5) × 4096)` for the `d` frames since the last job,
i.e. `speed` pixels per frame, and places the lines as they enter; `021d942c` keeps scrolling
until `next + 16 ≤ scroll` (13,666 px), then state 3 stands with the stopwatch still running.
The port: a 30-frame fade (`SetBrightness(…, 0, 0x1E)`, `021d8dd0`), then 0.86 px/frame from 0 to
13,666 px — 15,891 frames, **≈ 265.3 s** after the fade, three seconds before `ev29373` stops the
original. A second `step` after the end does not wrap.

## Display

The original draws the roll into a 256×256 four-bit bitmap on the sub screen's BG1 and sets the
BG's vertical offset (`021d9668`/`021d9188`); the cards take the top screen's BG3. The port draws
the same composition as quads on the screen the field would use (`App::draw_placeholder`): the
ground, then each visible line at `top − scroll`, with its alignment and colour. Colours 1 and 15
(ground and ink) come from the window resource at `GameResources+0x2C`, **[unknown]**: the port
uses a dark blue ground, white names and a pale gold for colour 5, like the title's placeholder.

**Limits:**

- the small font (`s7`, size 10) is not in the shared message-window atlas: every line is drawn
  with the message font (`me`) and aligned by its width, so the 125 headings are a few pixels
  wider than on the DS;
- the two screen layers are one quad frame in the enhanced layouts; the cards, the top screen's
  BG3 and the 3D ending scene behind the roll are not modelled;
- after the roll stands the interactive window returns to the title (the original ends `ev29373`
  and returns there); a headless run keeps the standing frame.

## Tests and evidence

- `the_scenario_credits_event_starts_the_roll` — queues `ev29350` on a real ROM, runs the app
  until the scenario starts it, and checks the parsed roll (470 lines, speed 0.86, end 13,666).
- `the_roll_plays_once_and_stands` — the fade does not scroll, 15,000 frames are not the end,
  the end is 13,666 px and a further step does not wrap.
- `the_opening_frame_shows_the_roll` — the ground and the opening headings at `top − scroll`
  one second in; with `DQ9_EVIDENCE_DIR`, rasterises the same quads to a PNG.
- `staffroll.rs` unit tests: the three tags, the room cap, a repeated group's height, a line
  without text.

Local evidence (`build/evidence/app-credits/`): `credits-first-frame.png` (`d12166fb35ed`, the
256×192 opening frame), `staffroll.bin` (`0e6809977979`, the extracted roll) and the script
dumps `stb-ev29350.txt`, `stb-ev29373.txt`.
