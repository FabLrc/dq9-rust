# Field menu and facility screens

`I` on the field opens the game's menu — **Items**, **Equipment**, **Attributes**, **Spells**,
**Close** (the port's own five rows), then **Misc.**, then the port's **Battle Records** — unless
a conversation, an event or a battle holds the player. A talk line
carrying
`<INN=n>`, `<CHURCH=n>` or `<SHOP=n>` opens that facility when its message window closes; the
conversation ends (trigger event 1, talk counters) only after the screen closes, in the order
of the game's talk task. Movement and roaming freeze while any of these screens is open, `R`
still switches the layout, and a map change closes them. `Enter`/`Space`/`Z` confirm,
`Backspace`/`X` cancel, arrows or `WASD` move, `H` puts a bag item into a held slot, `T` takes
a held item back, `Left`/`Right` switch the shop between buying and selling.

**Misc. → Quick Save** is the suspend save (`ov_002::02166168` entry code 7,
`ov_002::02169efc`). The list is the original's: the title and nine labels/descriptions of
`data/bin/menu/str_tm.gp2` (4000, 4001..4009, 4020..4028), drawn with the selected row's
description in the footer. It is the menu's sixth row, after the port's own **Close**: the
overlay's top-level menu is not read, and the five rows above are the port's, so the original's
list is appended rather than moved into a position it has not been shown to occupy. Only
Quick Save has a handler in this build; the other eight rows
draw greyed and do nothing. Choosing it asks message 4700 ("Do you want to make a quick save
log and suspend your game for the moment?"): "Yes" writes the suspend slot through
`App::quick_save` into `--suspend-out`, or into the `--save` container itself when that option
is absent, then shows 4702; "No" returns to the list. Without `--save` the entry says it has no
file and writes nothing. The original shows 4701 while the slot is written and returns to the
title screen after 4702; the port logs 4701, and once 4702 is dismissed the interactive app
shows the title (a headless run keeps the field menu), the way `ov_002::02169efc` returns
([`app/title.md`](title.md); [`re/save.md`](../re/save.md), § "The suspend slot").

**Spells → Zoom.** The leader's Spells screen keeps the healing spells described below and
adds a **Zoom** row when the Hero's learned-spell bit for place 60 is set in the character
record (`+0x111`, 9 bytes; `docs/re/spells.md`). Choosing it opens the **To where?** list:
the places of `data/map/loola.gp2` whose game-wide flag `0x200 + n` is set (learned when a
map of overlay 17's 18-halfword table loads), in ascending place order, as a snapshot taken
when the list opens. Confirming a place casts through `dq9_core::spell::cast_zoom`: on a
map of Zoom kind 2 the menu closes with the table's map, position and facing left as a
`MapChange { cause: Cause::Zoom { place } }`, which `App::step_service_changes` carries out
on the next fixed step through `change_map`; MP spent is the action's cost (0 for Zoom).
Under a roof (kind 1) it shows `strstd` 57 (the ceiling line), on a kind-0 map or with flag
`0x113a` set it shows `str_tm` 9016 ("But the spell fails."), an unknown place or an empty
list is refused with 9016, and a fallen leader is refused. The original's six-names-a-page
window with `n/m`, the fly-off/fade animation, the ceiling bump and the ship move are not
modelled; trigger action 166 (`0xa6`, which grants the spell bit) is not wired, so the row
appears only when the record already has the bit (a save or a direct `spell::learn`).

**Starflight Express.** When the action key starts a conversation on the train (`S14M01`,
room 6401) and the matching event-0 trigger of `triggerS14.bin` is a pure action 215
(`0xd7`), the conductor's service opens instead of a dialogue: `App::try_open_starflight`
reads the trigger file, `dq9_core::starflight::talk_call` evaluates it at the current story
track, and `Services::open_starflight` loads `data/bin/menu/str_ark.gp2` and overlay 17's
conductor table. The `Screen::Starflight` window lists the call's stops in the record's
high-half-first order (`str_ark` names 1..5) and **Cancel** (6), with line 100/200 as the
title; Up/Down move, Confirm chooses, X closes. A different stop leaves a
`starflight::Pending` (`leaving`/`arrival_scene` from the ROM table, destination map,
position and facing from the stop's own place); `App::step_service_changes` sets global
`+0x27b4` and changes map at the next fixed step through `change_map` (`Cause::Trigger`,
logging the scene ids in the status output). A stop the train already stands at asks line
101/201 (Yes = line 102/202 then the same-stop travel to the stop's own place with no scene;
No = line 103/203 and back to the list). A refused/unoffered stop is never a row, and
`dq9_core::starflight::choose` returns `Refusal::NotOffered` without touching state. The
window uses the port's seven-row facility rectangle (`WINDOW`), not the DS's own list
placement (the line is the title, not the field message window); the train cutscenes, the
leaving/arriving scene playback, the `ov_017::021a65c4` field transition and the late-game
whistle are not played, and event-1/event-11 action 215/216 records are not executed (see
[`re/starflight.md`](../re/starflight.md), § "Port model").

**Misc. → Quest List.** Entry code 6 (label 4007 of `str_tm`) opens the list built by
`ov_004::02166198` ([`re/quests.md`](../re/quests.md), § "The screen"). The port reads
`data/scenario/questmsg.gp2` (`questmsg_en.bin`, 185 quests), `questidtbl.bin` (the display
order) and `questorder3.bin` (chapter/step requirement) once with the field menu
(`quest_list::Data`). Rows are the quests whose save nibble (`+0x2cc`, snapshot taken by the
input handler from the trigger state before each key) is not state 0, in the order table's
slot order: the row reads `NNN  Title  [State]` with the port's labels `Available`, `Accepted`
and `Completed`, and the footer is the selected quest's description, or its completion text
once completed, with the chapter/step requirement appended when the offer names one. `Up`/
`Down` move, `X` returns to the Misc. list on row 6, and `Enter` does nothing. The original's
date lines (`str_que` 0/2, "Date Accepted:"/"Date Completed:") and month names (5-16) are not
drawn: the log's date halfwords have no established layout, and the port's labels are its own
words (the ROM's quest file carries none). No accolades screen: the accolade table
(`ttlname_<lg>.bin`, 444 titles, ids 2-454) and the save's 480-bit block are read
(`dq9_formats::quest::AccoladeTable`, `Slot::accolade`), but what awards each badge is the
`medal.stb` script, not read yet.


**Alchemy (`<RENKIN>`).** The Krak Pot's bare talk tag (`<RENKIN>`, code 7, overlay 6)
opens the Alchenomicon screen (`crates/dq9-app/src/app/services/alchemy.rs`): the 448
recipes of `data/bin/recipe.gp2` in By Name order (`NNN  result name`, `[made]` when the
save's `Alchemy` block records the recipe as made). Confirm opens the recipe's detail: the
result, each ingredient as `need x name (have n)` (greyed when the party's bag and held
items do not hold enough), the quantity in 1–9 changed with Left/Right, and the success
chance (an alchemiracle shows the better recipe's roll chance). Confirm crafts through
`dq9_core::alchemy::craft`: ingredients are consumed (bag, then held items), the result is
added to the bag, the recipe entries and the `Records` counters (`alchemy_performed`,
`alchenomicon_found`) move, and the message line reports the result; a refusal (missing
ingredients, full bag, unknown recipe) leaves the party and the progress untouched and says
why. `X` returns from the detail to the list, and from the list closes the facility; the
crafted state goes into the save through `App::save_state`. The Alchenomicon's category
tabs, By Type sort, the pot's `bm_rrb`/`str_ren` dialogue and the Try Your Luck flow are not
modelled (`docs/re/alchemy.md`).

**Battle Records.** The appended seventh row opens the save's records counters (`GameState+0x7540`; `Records`
in `dq9_core::records`) as the original's `str_jr` labels (120–125 for play time, battle
victories, alchemy performed, accolades earned, quests completed, grottoes completed and guests
canvassed; 130–133 for the four completion percentages, each count divided by its total: 307
monsters, 944 wardrobe, 232 items, 448 alchenomicon). The snapshot is taken from the loaded
save by the app (the save's `Monsters` block and `Alchemy` first word too); `Down`/`Up` move
over the rows and the last row, **Defeated Monster List**, opens the bestiary. The second timer
(`+0x04`) is shown as a Multiplayer Time row only when non-zero. The block's opaque fields and
the other Battle Records sub-screens are not read (`docs/re/records.md`).

**Defeated Monster List.** `Enter` on a known entry (defeats ≥ 1) opens its detail; unknown
entries stay `?????????` and do nothing, and `X` returns to the records screen on the opener
row. The list is the 307 bestiary numbers in number order, with names from
`data/prm/mon_list.gp2`; the detail reads `mons_info2.nat` (experience, gold, drop item ids),
`itemname.gp2` (drop names), `enchab.gp2` (habitat places), the save entry's defeated count and
obtained drop counts, and the selected description page of `mon_trv1`/`mon_trv2` in the footer.
`Enter` flips between the two pages when the save entry has flag bit 10 and `mon_trv2` has text;
`X` returns to the list. The detail labels are the port's own words; see
[`re/records.md`](../re/records.md). No sort/filter menu, habitat visited bits or other Battle
Records screens are modelled.

The rules live in `dq9_core::facility` and `dq9_core::party`;
`crates/dq9-app/src/app/services.rs` adds the ROM tables, the cursors and the transfer into
`Party`, and [`re/facility.md`](../re/facility.md) records what was read. A transfer moves **one**
copy and preflights the real destination, because `Bag::add` reports success while clamping a
full stack of 99: a swap that cannot store the old copy restores the chosen one, so no copy is
ever lost. Field item use and the leader's healing spells run through
`dq9_core::battle::resolve_action` with the battle's range table, healing cap and MP cost; a
group heal (Multiheal) resolves every living member in party order and spends MP once; a dead
member is never a target and a dead leader has no enabled command.

Equipment changes rebuild only the drawn hero (`AnimatedScene::replace_hero`), in the same
scene model and instance slots, at its live pose and gait; the field's cast, talk counters,
doors, events and generators are untouched and no map trigger replays. The inn moves the day
clock (time, lighting and the trigger's `time_of_day` follow) and heals the living only; the
church's Resurrection, Purification and Benediction charge the price the core computes and name
the member, Divination is free and returns to its row, and Confession runs the church's own state 3
(`ov_003::02159d0c`): the greeting 1010 asks to record the adventure log, "Yes" shows 100 while the
live state (the hero's look included, `+0x160`) is written into the save's current normal slot
(sealed, mirrored, through a temporary file and a rename — `--save-out` when it is given, else the
`--save` container itself), then 1011
and 1013; "Yes, continue" farewells with 1090 and returns to the field, while the rest (1015, which
opens on No) ends with 1014 and 110 and **returns the interactive app to the title screen**
(`App::end_session`: the original stays on 110, the port shows the title; a headless run only
sets `session_over`). Without `--save`
there is no container: the entry says so in its own words and nothing is written. The lines, their
initial rows and their order are in [`re/facility.md`](../re/facility.md), § "The Confession".

Known limits: the Spells → Zoom destination list uses the port's seven-row window (the
original shows six names a page with `n/m`) and its cast has no flight or ceiling animation;
the 9005 "casts Zoom." line is not drawn (the cast is logged in the status output), and
the destination's ship move is not modelled; every facility screen except the Confession is drawn in one window 248×184 at
(4, 4) of the screen the field does not use (`WINDOW`, `MARGIN` [12, 10], seven 18 px rows); the
DS keeps the field's own message window on the lower screen and the list beside it, and the
Confession now does the same (§ "The Confession's screen" measures both); the colours and the
title/footer are **[hypothesis]**;
vocation restrictions on equipment are not modelled; a field item used at full HP still spends
the copy; the church's coffin line, Benediction's unequipping and the inn's guest lines are not
modelled; buying or selling is one copy per command and a partial purchase is not offered; a
sale at the gold cap is the documented **[hypothesis]**; the Confession's 1018 (another's
world) variant is not modelled; its trigger 0xC fires but has no consumer on the EU build (0
event-12 rules), jingle 60 plays at the Yes step, and after 110 the session ends rather than
staying on the line.

Evidence (`build/evidence/j4-field-services/`, native windows on the European ROM, sha256
prefixes): menu `field-menu.png` (`6669e1ad98e4`), held-item swap and use `held-swap.png`,
`held-use.log` (`298cdf4a7336`), equipment and attributes `equipment.png` (`f0d25fe2a8aa`),
`attributes.png` (`0379109e4882`), paid shop `shop-paid.png` (`cecbfc5c446c`, gold 100 → 92, one
herb), inn `inn-rested.png` (`94a10396507b`, the living healed, the dead untouched),
resurrection `revival-done.png` (`39dc17c14e4d`, 0 → 30 HP for 60 gold), Divination
`divination-result.png` (`044932510558`), Multiheal `multiheal.log` (`a691caa6479f`), Fullheal
`fullheal-after.png` (`c24ecb26688e`, HP 20 → 80 for 24 MP) and a dead actor's visible refusal
`dead-actor-refusal.png` (`f9f2c74e00c2`). The same transitions are covered without a window in
`app/services/tests.rs`, including the bounded hero replacement (alternating outfits keep the
model, instance and texture counts and the texel storage stable, and a failed resource leaves
the old rig drawn). The Confession's flow log
`build/evidence/v3-save-menu/confession.log` (`dc81ea6db300`) prints the line sequence the run
walked and names the file written with `--save` untouched, and its byte-level shape is
`confession-diff.txt` (`ddfd2b93169a`); the drawing itself is captured on both sides in
§ "The Confession's screen".

## The Confession's screen

Issue #36, captured on the European ROM (`build/evidence/j5-confession-capture/`): the demo save
loads into C01M09 at night with the priest straight ahead, so Continue, one A on his line, one on
the church's list and one on its first row reach it (`drive.py` and `run-ds.sh` drive the melonDS
DS core frame by frame; `drive-port.ps1` and `run-port2.ps1` post the same keys to the port's
window). The frames are 256×384, both screens, the upper one first; the church is drawn on the
lower one.

What the DS draws, measured from the pixels (`measure.py`, `geometry.txt`):

| window | rectangle, lower screen | notes |
|---|---|---|
| the line | x 3–252, y 117–188 (250×72) | three text rows 20 px apart, the first at y 129, the text's left edge x 16; the field's message window, `talk.rs` `WINDOW` [2, 116, 252, 74] |
| the answer | x 215–252, y 73–114 (38×42) | "Yes" over "No", an orange arrow on the selected row, over the right end of the list |
| the service list | x 153–246, y 15–110 | its six rows, the chosen one highlighted orange; up for the whole Confession |
| the status window | x 9–118, y 17–94 | HP/MP bars, level |
| the purse | x 162–246, y 1–14 | 38754G |

The sequence: `ds-greeting-1.png` (`7c6643780bbf`) is 1010's first page typing and
`ds-greeting-2.png` (`5815b0da0a63`) its page complete; `ds-greeting-question.png`
(`d1f45271bbdf`) is 1010's second page with the answer window, arrow on Yes; `ds-saving.png`
(`3b75147a57ea`) is 100 with a quill at the lower right; `ds-recorded.png` (`b472e290f3c8`) is
1011 and the "▼" marker the window shows while it waits; `ds-continue-question.png`
(`7eeeafb95405`) is 1013 with the same window on Yes and `ds-continue-no.png` (`bd35cdb73fda`) it
moved to No; `ds-farewell.png` (`d137eaed92d4`) is 1090, with the list and the status window
**closed**; the rest's `ds-resting.png` (`5c6e7a5ff00b`) is 1014 on a black screen and
`ds-power-off.png` (`a24cc1379689`) is 110. `ds-menu.png` (`4747e6662224`) is the list before it.

**The order of the write.** The DS shows 100 *before* it writes: with no key the cartridge does
not change over 3000 emulated frames (50 s), the key that ends 100 starts the writer — the
cartridge's first changed byte arrives within 10 frames of that key — and 1011 is up 700 frames
later without another key. The port writes on the Yes and then waits for the key on 100: the same
lines in the same order, the write one step earlier.

**The write itself**, against the DS's own cartridge: `demo-in.sav` (`cf0f43b43e52`) →
`ds-cartridge.bin` (`cfcc3c0933e4`) changes 506 bytes of slot 0; the port's `--save-out` image of
the same visit, `port-out.sav` (`6bc818730032`), changes 126 and every one of them is one the DS
changes too (the DS's 380 others are its live session's own field state).

**What the port drew before** (`port-*.png`, the same save and priest): one window at `WINDOW`
[4, 4, 248, 184], on the screen the field did not use (`draw.rs`,
`screens.overlay_for(…).unwrap_or(screens.top)`), seven rows 18 px apart, text at x 16 — so the
three-row window, the list, the status window and the purse were all gone. Both answers were rows of
that window at x 16/28, y 134/152, and **no cursor was visible**: the marker was a `>` glyph
(`confession_quads`) and the game font draws `>` blank (`font-arrow.png`, `244470c07509`:
`dq9re font --text ">Yes"` measures 21 px and inks only "Yes"), so `port-continue-no.png`
(`cbc9906f04e5`) and `port-continue-question.png` (`b41da60f559c`) differed only in the animated field
behind the window: the rows were the same pixels. `port-greeting.png` (`5f7bf51eab36`) also showed
1010's two pages at once, `port-saving.png` (`d44e19412d75`) 100, `port-recorded.png`
(`9c48a6eb45a5`) 1011, `port-farewell.png` (`2fbc14670095`) 1090 and `port-resting.png`
(`169e61c730d4`) 1014 in the same window, where the DS closes the list and then goes black;
`port-power-off.png` (`f3ecabca43e7`) is 110. The cursor, the paged 1010 and the window were
issue #64.

**What the port draws now** (`build/evidence/church-confession-screen/`, the same demo save and
priest, keys posted to the native window): `03greeting.png` (`aa77135dab`) is 1010's first page in
the field's own message window (`talk.rs` `WINDOW` [2, 116, 252, 74]) at the bottom of the field's
screen — the rectangle the DS measures at x 3–252, y 117–188 — with the six-row service list at
x 153–246, y 15–110 (the chosen row orange), the party's status window at x 9–118, y 17–94 (a row
a member: level, then HP and MP bars) and the purse at x 162–246, y 1–14 (`38754G`).
`04question-yes.png` (`c32adf20cc`) is 1010's second page, "And would you permit me to record your
works in the adventure log?", with the 38×42 answer window at x 215–252, y 73–114 over the list's
right end and an **orange triangle** on Yes (a quad, the font's `>` being blank);
`05question-no.png` (`f1614a7045`) is the same window with the cursor moved to No. The action key
pages 1010 first (`03greeting` → `04question-yes`) and the answer window takes a key on the line's
last page only, as the DS's own page wait does; the `*: ` style marker that opens each page is not
drawn. The Confession is the one facility screen drawn on the field's own LCD, over the 3D view
(`Services::draws_over_field`), so a two-screen layout shows it where the DS shows it; the other
facility screens keep the screen the field does not use.

Still different: the answer window's fill lets 10 % of the list it covers through (`talk::FILL`);
the list cuts a label wider than its window ("Confession (Sav"); and a page taller than the
window's three rows shows its last three (`CONFESSION_ROWS`) — the state the DS's scroll leaves
the window in after typing, since the facility screens do not type.

Controls here absorb the field's: `T` is "take a held item back" while a screen is open and the
next time of day otherwise.
