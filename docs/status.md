# Project status

Rewritten by the coordinator at integration; no history log.
Plan: [`roadmap.md`](roadmap.md); rules: [`../AGENTS.md`](../AGENTS.md).

## Status as of December 13, 2026 (evening)

**v0.1 functional natively; v0.2's native, browser and headless criteria are met by the pilot, the
hand-played one is not** (the pilot plays with the real battle engine to **event 2750**; the final tree of
that stretch, `bfe09ec`, passed the full `-Only long` route, 1043 s).

**v0.3's criteria are met**: the title screen ranks and resumes the DS slots; creation asks name, sex, face,
hair, colours, skin and eyes; the Confession and Quick Save write the normal and suspend slots; the **DS
loaded** the normal save and **accepted and resumed the written suspend slot**, and the port's post-load
slot image is **byte-identical to the DS's**.

The current wave added the J5 bank and skill-panel flows, the map screen's modes 1/3, the hero's per-part
kind and armour palettes, the hosted-page title pass, a macOS CI job and a docs link/spelling gate. The
`dq9-app` test binary is ~22 s warm.

## Integrated on main (every batch passed `verify.ps1 -RequireRom`)

| Area | Batches (commit) |
|---|---|
| Title, creation, saving | title 7ab28ae; creation b13104c + e834c4f; suspend 4f084cb + 0752ab0 + 8e357ae; appearance 33694a6 |
| Battle | `v4-` needle a1e5755, metal 025228f, family d2893c1, buff 71022a0, tension 34d7123, psyche 3971480, gone targets 4e6d99d; damage-handler inventory 2d83815 |
| J5 field and screens | skill points 470483b + 41bbe75; bank 82e4328; talk pivot e21e6b6; map modes ab3a666 |
| Render and Web | hero palettes f52f85f; map scroll 92b53cb; hosted-page title pass 1ec77a3; favicon 71569ec |
| Tooling, CI, docs | `dq9re` region gate 0b64d85; cargo-deny ce9422d; macOS job 6c3c89e; docs gate aab4b46; quick start e2d7c16; test stop bf8888e |

## Limits recorded, not hidden

- **Suspend save**: the `--save` boot path still takes the normal slot first; the Web page keeps its
  uploaded bytes; the DS's story-word refresh (19.2.1 vs 19.3.1) and codes 4/6/7 are not modelled.
- **Creation**: the 3D preview page, page 2's face offset and the original keyboard layout stay unknown.
- **Battle**: B13 (tension at 100) is not portable; Egg On/action `0xDB` stop at reach 8; the acting-unit
  redirect is unreachable; action `0x61`'s second blow, the combo gate's second bit and the 66 handlers
  (inventoried) stay refused.
- **Bank**: the line exists for chapters C,D,E,G,I,J,K,L,M,N,O,Q only; the amount window's key direction and
  column wrap, and what a line with words around `<BANK>` does, remain unread.
- **Map screen**: modes 1/3 are read from the code, not observed on a DS; the tab and `.obg unknown_03` are
  still open; marks place sprites, never a marker tile.
- **Hero**: no melonDS capture for the remaining palette difference; `+0x16` for armours other than 13007,
  and the default records 1000/994 as their own models, stay open.
- **Companions, church, balloons**: scene formation, an airborne follower's angle, the state-2 mirror, the
  Confession's trigger `0xC`, and a real balloon line stay open.
- **Skill panel**: the member picker, stylus, Yes/No prompts and the extras' source are unmodelled.
- **CI**: `test-macos` and `docs` are non-required until each has a full green cycle on `main`.

## Next

(1) J5: tactics (#18, running), the map tab (#34), the DS Confession capture (#36), shops beyond Angel
Falls, vocations and party management; (2) the user's recorded hand-played run and the browser pass;
(3) more original references and the remaining `re/*.md` unknowns.
Pages deploys on each push to `main`; evidence stays local under `build/evidence/<batch>/`.
