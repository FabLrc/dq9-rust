# Project status

Rewritten by the coordinator at integration; no history log.
Plan: [`roadmap.md`](roadmap.md); rules: [`../AGENTS.md`](../AGENTS.md).

## Status as of December 14, 2026 (night)

**v0.1 functional natively; v0.2's native, browser and headless criteria are met by the pilot, the
hand-played one is not** (the pilot plays with the real battle engine to **event 2750**; the final tree of
that stretch, `bfe09ec`, passed the full `-Only long` route, 1043 s).

**v0.3's criteria are met**: the title screen ranks and resumes the DS slots; creation asks name, sex, face,
hair, colours, skin and eyes; the Confession and Quick Save write the normal and suspend slots; the **DS
loaded** the normal save and **accepted and resumed the written suspend slot**, and the port's post-load
slot image is **byte-identical to the DS's**.

This wave added the full party on the battle scene, the airborne follower and the state-2 mirror, the core
companion scene formation and live down flags, Needle Shot's guard-3 `1.0` and rider 20's instant-death
roll, the weapon-element re-multiply and the coin's second resistance, action 0x61's second blow, the
combo gate refutation, Alltrades Abbey's change/revocation and its `<DAMA>` tag, Patty's party management
at Quester's Rest (recruit, leave, order, save counts), the reach-8 actions (Egg On, `0xDB`), the Abbey's
three story gates and `<DAMA_SATORI>`, the chapter-2 trigger/stb unknowns (Story So Far, the no-blob-shadow
native 571), the field's confirmed loader-0 map screen, the DS shop purchase/sale oracle (buy 150, sell 4),
the field formation/alpha wiring and the battle's live-status write-back, the Confession's trigger/jingle,
the ending credits roll, the real `<QES>`/`<EXC>` balloon lines and the save-loaded trigger table, the
Confession screen's three DS-measured defects, the next shop (Stornway's weapon shop, `shop 0`), a refreshed
unknown-marker index, Zoom (`92e3b44`), the quests/accolades tables and Quest List (`d2b0d7b`), the
bestiary and Battle Records (`fb3be4f`), the alchemy recipe flow and Alchenomicon (`ba6a1a7`), the grotto
generator (`8052ed3`), the five battle statuses (`81801b6`), B13's tension-100 immunity (`2d41e6a`), the
acting-unit redirect (`2a05eee`), the Starflight Express travel (`09ca548`), the DS capture of the real
balloon line (`daf8526`), the battle
exit/fled oracle capture (`9bed13a`), the `02163c80` wipe-test rule (`9f62c4d`), native 554's text-blip
voice (`ec28116`), the REA/Linux raw-ARM notes, and the NitroSDK classification.
**Model policy: DeepSeek only** (user decision 2026-12-13; no Anthropic models).

## Integrated on main (every batch passed `verify.ps1 -RequireRom`)

| Area | Batches (commit) |
|---|---|
| Title, creation, saving | title 7ab28ae; creation b13104c + e834c4f; suspend 4f084cb + 0752ab0 + 8e357ae; appearance 33694a6 |
| Battle | `v4-` needle a1e5755, metal 025228f, family d2893c1, buff 71022a0, tension 34d7123, psyche 3971480, gone targets 4e6d99d; damage handlers 2d83815; party tactics fede384; companions ed9b711; needle rider 20 c84e220; weapon element 92c305d; combo refutation 093cc4c; action 0x61 ed124cf; reach 8 9113d48; status write-back d3b6b1b; statuses 81801b6; tension immunity 2d41e6a; redirect 2a05eee |
| J5 field and screens | skill points 470483b + 41bbe75; bank 82e4328; talk pivot e21e6b6; map modes ab3a666; map tab e23ef37; map dots c8abaf0; shop 0 e518b7b; airborne follower 89bd056; formation core 2540e85; vocations 84a8a1c + tag 5a7cab1 + gates f309aa2; Quester's Rest 8b19b44; loader mode 87874ec; shop oracle c8b384d; formation wiring 97a49a2; zoom 92e3b44; quests d2b0d7b; records fb3be4f; alchemy ba6a1a7; grottoes 8052ed3; Starflight 09ca548 |
| Render and Web | hero palettes f52f85f; creation preview a8d17c9; hosted title pass 1ec77a3; favicon 71569ec; accessibility 29e0958; Time select 0e94441; live-region announcements ef020aa; credits roll e33d665 |
| Tooling, CI, docs | `dq9re` gate 0b64d85; cargo-deny ce9422d; macOS job 6c3c89e; docs gate aab4b46; quick start e2d7c16; test stop bf8888e; unknown index 6ffdfe4 + refresh 97bfe4a; DS Confession ef87de5; devcontainer ed23831; map dots bbad32b; REA/Linux 36a7c4e; trigger/stb ch.2 f209d6d; church jingle 4be116b; real balloons f2f0954 + DS capture daf8526; native 554 ec28116; encounter oracle 9bed13a; escape rule 9f62c4d |

## Limits recorded, not hidden

- **Suspend save**: the `--save` boot path still takes the normal slot first; the Web page keeps its
  uploaded bytes; the DS's story-word refresh and codes 4/6/7 are not modelled.
- **Creation**: the preview page and the five size presets are modelled (`a8d17c9`); page 9, the `0xd95`
  mode, the original page-10 view vectors and the keyboard's second glyph page stay open.
- **Battle**: B13's tension-100 immunity is modelled (`2d41e6a`); sleep, paralysis, confusion,
  poison/envenomation and lost turns are modelled (`81801b6`), while rider-based added effects on kinds
  1/3/4/5/9, weapon/equipment
  added effects, cure-all/resurrection kinds and poison write-back to the party record stay open. Reach 8 is modelled (Egg On 168/330, action `0xDB`),
  but the ROM's Egg On users are all AI mode 2, refused upstream, so its AI arm is unit-pinned; reaches 6
  and 7 remain unmodelled. The acting-unit redirect is modelled (`2a05eee`): queued categories 4/5/9,
  reflect trait/skill panel 54 (equipment flag bit 18), redirect resolution, tension gate and action-1
  return; kinds 31/32, categories 6–8, status bits `0x800`/`0x2000`/`0x400`, action 0x61's redirect and
  `func_02154c68` stay bounded. The 66 damage handlers are inventoried but refused; the six tactics are modelled
  with the want draws and handlers, but the AI is partial (battle-length/action-score estimates are
  `[hypothesis]`) and the acceptance route stays Follow Orders. Needle Shot's rider 20 is modelled, but what
  sets the target's `+0x14` bit 22 is `[unknown]` and the resolver does not write the cleared bit back; the
  weapon's own added-effect accessor (`func_0208569c`) and the elemental-weakness arm
  (`0x021e6f8c-0x021e71b8`) stay unmodelled; a companion's body width is the hero's 0.25 `[hypothesis]`.
  Action 0x61's second blow is modelled; the app still shows one damage popup per target and the two
  `RollAccuracy` status gates above `param_7` are unmodelled. The combo gate is action `+0x2C` bit 27 plus
  the `damage >= 1.0` floor; bit 26 does not exist (0 of 681 records carry it) and the decompiler's
  bit-26 read is refuted.
- **Bank**: the line exists for chapters C,D,E,G,I,J,K,L,M,N,O,Q only; the amount window's key direction and
  column wrap, and lines with words around `<BANK>`, stay unread.
- **Map screen**: modes 1/3 are read from the code, not observed on a DS; the field's loader mode is
  confirmed (`87874ec`): both field entries pass loader 0, so kind-2 maps draw mode 0, with only the
  kind-`0x43` treasure-map task or a kind-0 map with a grotto substituting another loader. The dot comes
  from `obj_mm.pac` cell 5 (`bbad32b`), but the runtime per-character colour source is `[unknown]` and the
  name strips still come from the loose `obj_minimap` panel.
- **Hero**: no melonDS capture for the remaining palette difference; `+0x16` for other armours, and the
  default records 1000/994 as their own models, stay open.
- **Confession**: the three #64 defects are fixed (`cd8733f`); the trigger `0xC` fires on the Yes step and
  has no consumer on the EU build (0 event-12 rules in the 76 `trigger*.bin`), jingle 60 plays before the
  write (`4be116b`). The answer fill's 10% show-through, a list label cut at the window edge, a page taller
  than three rows showing its last three, the 60-frame hold, the link-session variants and the cures'
  jingle 59 remain documented.
- **Credits**: the text roll plays from `ev29350` (`staffroll.bin`, 470 lines, 0.86 px/frame, 30-frame fade)
  and the interactive app returns to the title once it stands (`e33d665`). The five `<CEN>` cards, the 3D
  ending scene and the `s7` heading font are not modelled; the roll enters at the event's start because
  the cutscene layer does not surface native 811; no window capture (the test rasterises the quads).
- **Zoom**: the five ROM tables, the cast/arrival (map, position, facing; the ship flag adds values 9–12)
  and the destination menu are modelled (`92e3b44`). Open: trigger action `0xa6` (the Observatory's
  `166 : 60`) is not handled in `trigger/action.rs`, so no event sets bit 60; a save carrying the bit or a
  direct `spell::learn` offers Zoom.
- **Balloons**: real `<QES>` (`R01Q0` record 24) and `<EXC>` (`M11Q0` record 3) lines render with their
  sheets; both sheets have one frame and the hold is 60 fixed steps; the save-loaded trigger table now
  carries the party/characters so record 24/context 222 is reached (`f2f0954`). The DS capture is done
  (`daf8526`): Pavo's `<QES>` raises at frame 3520, holds 60 frames and clears at 3580; the third `<EXC>`
  is bounded to the missing map-1200 state, the projected-point deviation is bounded. The capture exposed
  a port deviation: the DS hides the window via `<WIN_OFF>` and suspends dialogue interpretation under the
  balloon, while the port ignores `0xFF26`/`0xFF27` and keeps stepping (tracked separately).
- **Shop**: Stornway's weapon shop is modelled as `shop 0`; the DS oracle is captured (`c8b384d`): the day
  line opens it from the counter's north zone, buying a copper sword costs 150 (38,754 → 38,604) and
  selling a herb gives 4; item 20003 is **Rapier**. Open: which bag copy the shop fills/debits (the
  save-loaded copy stays unchanged), the harness's cursor navigation, and the per-press step count.
- **Trigger/stb**: chapter 2's Story So Far action (`0xc5`) and the no-blob-shadow native 571 are read
  (`f209d6d`); native 554 selects the message text-blip voice (`0`/`1`/`2` → base effects `10`/`12`/`11`,
  gated by `W+0x19b3`/`W+0x19b2`; `ec28116`), and the port mirrors the `MsgWin_Show` reset on native 400.
  Open and scoped are a reader of `GameState+0x75a8`, the placement bit `0x40` reader, a writer for the
  skip word `+0x40`, and the compiler encoding of `0x16`'s operand.
- **Starflight Express**: the five stops, triggerS14 actions 215/216, core stop/ride/same-stop logic and the
  app station list/travel are modelled (`09ca548`); a continuous ROM test reaches 4504, returns to 6401 and
  goes on to 20007. Open and bounded in `docs/re/starflight.md`: scene playback and natives 807/810/834,
  event-1/11 215/216 execution in the app, reboarding doors/cause at 20007/20034, same-stop `021a65c4`, and
  the absent `<ARKSANDY>` path.
- **Encounter**: the oracle captures a won battle exit and a single-player fled fight (`9bed13a`): both
  reset and hide the roamer at the exit, and the single-player recent ring stays empty. `ov_000::02163c80`
  is a **boss/session wipe test, not an escape**: it returns 1 only when no living member of the active
  party order is in the battle and a living member in slots 0..3 stands outside the battle party bitmask
  (`9f62c4d`); a normal four-member fled fight keeps all living members in the battle list, so it is 0.
  The loss case is bounded (the demo party cannot lose to F02's level 6–12 monsters); the 1 branch stays
  unobserved. The capture contradicts the port's fled settlement (`Roamers::settle` keeps a fled roamer in
  state 9) — tracked separately.
- **Grottoes**: `tdata_<lg>.pac` (16 tables) and the deterministic generator (floor tiles, stairs, map
  metadata, chests/ranks/contents, drops) are translated (`8052ed3`), plus the legacy boss maps/treasures.
  Validation against Grotto-Searcher: 9,706 floor cases across 967 maps and all 32,768 rank-02 seeds, 0
  mismatches. Open: `LegacyBossStats`/level-up moves, the stats-driven alternate choice,
  `UpdateFollowingCompletion`, `GenerateNewMapQuality`, `GenerateMapLocation` and
  `TreasureMapMetadata::InitialiseAs*` (the caller passes seed/quality/location); the save's
  `TreasureMaps` block stays opaque.
- **Alchemy**: the recipe table, the save `Alchemy` block, the craft/refusal/roll/progress rules and the
  `<RENKIN>` Alchenomicon list/detail/craft screen are modelled (`ba6a1a7`); the save round-trips.
  Open: category tabs/By Type sort, the pot's `bm_rrb`/dialogue lines, the animation and the free Try Your
  Luck screen; port words on screen; `field13`'s first word, the exact refusal wording and recipe-book
  world locations are not established.
- **Bestiary and records**: the bestiary tables (`mon_list`, `mons_info2`, `enchab`, `str_sml`, `str_jr`,
  `mon_trv1/2`) and the typed save `Records`/`Bestiary` views are read; `dq9_core::records` models the
  counters (caps, percentages, battle/drop updates); Misc. → Battle Records and the Defeated Monster
  List/detail page are drawn (`fb3be4f`). Open: the second timer (`+0x04`) meaning and whether the two
  overlay-8 rows are play/multiplayer time; the other Battle Records sub-screens, entry codes and the rank
  word/second block stay opaque; the `enchab` visited-place bits and overlay-14 filters are not modelled;
  the `mons_info2` floats are read but not interpreted; several detail labels are the port's own words.
- **Quests and accolades**: the quest tables (`questmsg`, `questidtbl`, `questorder3`, `questcancel`) and
  the accolade names (`ttlname`, 444 entries) are read; `dq9_core::quest` models offer/accept/complete/
  cancel, the 8-entry log and `offerable`; the save exposes `Slot::quest_log()` and `Slot::accolade(id)`
  while preserving the blocks; Misc. → Quest List (entry 6) is drawn (`d2b0d7b`). Open: completion grants
  (event scripts) are not run; `questorder3` field 1 and the room byte stay raw; `QuestTimers` and the
  log's per-quest values have no layout; accolade conditions/rewards (`medal.stb` + event scripts) are not
  read and there is no accolade screen; `write_into` leaves the quest log untouched.
- **Quester's Rest**: Patty's party management is modelled (`8b19b44`): the `<LUIDA>` tag, the
  four-member party, the standby list `min(n+8,12)`, recruit/leave/order and the save counts/order
  round-trip. Recruit a Friend (overlay 9), Part With a Friend, guest lists, the window layout, the
  `+0x56b>>4` refusal at lines `0x54/0x55`, and the counter's own `<RIKKA>` Stay/Rest menu stay open; a
  save capacity word above 4 is written as loaded and order bytes past the party count are not normalised.
- **Vocations**: change/revoke, the `<DAMA>` tag, the Abbey's three story gates and `<DAMA_SATORI>` are
  modelled (`f309aa2`); mode 1 is unreachable on the EU cartridge (no `<DAMA_SATORI>` in the 272,484
  compiled messages), so it is supported only if a line ever carries it. The `str_dam` ceremony lines,
  curses, per-vocation equipment/bag moves, spells and the first-revocation medal/titles stay open; maxima
  after a change come from the level row (seeds/equipment not folded).
- **Companions, church, balloons**: the airborne follower's angle and the state-2 mirror are modelled
  (`89bd056`); the scene formation, live down flags and inherited alpha are wired (`2540e85`, `97a49a2`):
  `Character` carries the live `Status`, the app takes the down flags from it, a type-9 traversal starts the
  formation and `dq9-render` applies the per-companion alpha. Battle writes the word at the fight's exit
  (`d3b6b1b`). Open: the word is synced at the exit, not per hit; record bits 1/2 are a `[hypothesis]`; the
  type-9 trigger substitutes the leader's facing and can restart while the leader stays in the zone; the
  walk destination fields and `+0x31`'s extras are not carried; `Object_Place`'s `Save_Warp+0x6c` branch is
  dead on the EU build.
- **CI**: `lint`, `test`, `wasm`, `coverage`, `deny`, `docs` and `test-macos` are required.

## Next

(1) the user's recorded hand-played run to 2750 and his `--screens original` default test; (2) the J5
backlog beyond Angel Falls: the remaining chapter-2 trigger/stb readers, quest grants/accolade conditions,
bosses and the ship; (3) the post-#22 refinements: the per-hit status write, the
type-9 walk vectors, and the dead `Save_Warp+0x6c` door-arrival branch; (4) the credits' `<CEN>` cards and
3D ending, the balloon `<WIN_OFF>`/interpreter-suspend deviation, Zoom's trigger action `0xa6`, the fled
roamer settlement, and the remaining `re/*.md` unknowns.
Pages deploys on each push to `main`; evidence stays local under `build/evidence/<batch>/`.
