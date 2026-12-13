# Project status

Rewritten by the coordinator at integration; no history log.
Plan: [`roadmap.md`](roadmap.md); rules: [`../AGENTS.md`](../AGENTS.md).

## Status as of December 13, 2026 (night)

**v0.1 functional natively; v0.2's native, browser and headless criteria are met by the pilot, the
hand-played one is not** (the pilot plays with the real battle engine to **event 2750**; the final tree of
that stretch, `bfe09ec`, passed the full `-Only long` route, 1043 s).

**v0.3's criteria are met**: the title screen ranks and resumes the DS slots; creation asks name, sex, face,
hair, colours, skin and eyes; the Confession and Quick Save write the normal and suspend slots; the **DS
loaded** the normal save and **accepted and resumed the written suspend slot**, and the port's post-load
slot image is **byte-identical to the DS's**.

This wave added the bank, the map screen's modes 1/3, tab and dot records, the hero's part palettes, the
hosted-page title pass and Time select, a keyboard/accessibility pass, the DS Confession capture, the
unknown-marker index, and the `docs` job now required in CI. **Model policy: DeepSeek only** (user decision
2026-12-13; no Anthropic models).

## Integrated on main (every batch passed `verify.ps1 -RequireRom`)

| Area | Batches (commit) |
|---|---|
| Title, creation, saving | title 7ab28ae; creation b13104c + e834c4f; suspend 4f084cb + 0752ab0 + 8e357ae; appearance 33694a6 |
| Battle | `v4-` needle a1e5755, metal 025228f, family d2893c1, buff 71022a0, tension 34d7123, psyche 3971480, gone targets 4e6d99d; damage handlers 2d83815 |
| J5 field and screens | skill points 470483b + 41bbe75; bank 82e4328; talk pivot e21e6b6; map modes ab3a666; map tab e23ef37; map dots c8abaf0 |
| Render and Web | hero palettes f52f85f; hosted title pass 1ec77a3; favicon 71569ec; accessibility 29e0958; Time select 0e94441 |
| Tooling, CI, docs | `dq9re` region gate 0b64d85; cargo-deny ce9422d; macOS job 6c3c89e; docs gate aab4b46; quick start e2d7c16; test stop bf8888e; unknown index 6ffdfe4; DS Confession ef87de5 |

## Limits recorded, not hidden

- **Suspend save**: the `--save` boot path still takes the normal slot first; the Web page keeps its
  uploaded bytes; the DS's story-word refresh and codes 4/6/7 are not modelled.
- **Creation**: the 3D preview page (overlay 9 page 10), page 2's face offset and the original keyboard
  layout are being modelled in the running `j5-creation-preview`.
- **Battle**: B13 (tension at 100) is not portable; Egg On/action `0xDB` stop at reach 8; the acting-unit
  redirect is unreachable; the 66 damage handlers are inventoried but refused; the tactics AI is partially
  modelled (estimates marked `[hypothesis]`).
- **Bank**: the line exists for chapters C,D,E,G,I,J,K,L,M,N,O,Q only; the amount window's key direction and
  column wrap, and lines with words around `<BANK>`, stay unread.
- **Map screen**: modes 1/3 are read from the code, not observed on a DS; the dot still uses the stand-in
  until the app passes `obj_mm.pac` (#66); the runtime per-character colour source is `[unknown]`.
- **Hero**: no melonDS capture for the remaining palette difference; `+0x16` for other armours, and the
  default records 1000/994 as their own models, stay open.
- **Confession**: the port's answer cursor is invisible, 1010 is one page, and the window is on the upper
  screen — filed as #64.
- **Companions, church, balloons**: scene formation, an airborne follower's angle, the state-2 mirror, the
  Confession's trigger `0xC`, and a real balloon line stay open.
- **CI**: `lint`, `test`, `wasm`, `coverage`, `deny`, `docs` and `test-macos` are required.

## Next

(1) finish the running tactics (#18) and creation-preview (#31) batches; (2) the J5 backlog: shops beyond
Angel Falls (#6), vocations (#20), Quester's Rest (#46); (3) the follow-ups #64 (Confession screen), #65 (Web
announcements) and #66 (map dots); (4) the user's recorded hand-played run.
Pages deploys on each push to `main`; evidence stays local under `build/evidence/<batch>/`.
