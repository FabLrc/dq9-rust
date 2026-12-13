# Project status

Rewritten by the coordinator at integration; no history log.
Plan: [`roadmap.md`](roadmap.md); rules: [`../AGENTS.md`](../AGENTS.md).

## Status as of December 13, 2026

**v0.1 functional natively; v0.2's native, browser and headless criteria are met by the pilot, the
hand-played one is not** (the pilot plays with the real battle engine to **event 2750**; the final tree of
that stretch, `bfe09ec`, passed the full `-Only long` route, 1043 s).

**v0.3's criteria are met**: the title screen ranks and resumes the DS slots; character creation asks the
name, sex, face, hair, colours, skin and eyes; the Confession and Quick Save write the normal and suspend
slots; the **DS loaded** the normal save and **accepted and resumed the written suspend slot**, and the
port's post-load slot image is **byte-identical to the DS's**.

This wave delivered the skill-point panel (allocation rule, save field, Misc screen), the same-map pivot
release, the `dq9re` European-image gate, a Pages favicon, the 66 damage-handler inventory, cargo-deny in
CI and the contribution quick start. `dq9-app`'s test binary is 22.4 s warm (was 70 s in the same
conditions).

## Integrated on main (every batch passed `verify.ps1 -RequireRom`)

| Area | Batches (commit) |
|---|---|
| Title and creation | `v3-title-screen` 7ab28ae, `v3-character-creation` b13104c, `v3-save-appearance` 33694a6, `v3-character-appearance` e834c4f |
| Saving | `v3-suspend-saveout` 4f084cb, `v3-base-attributes` d80a00a, `v3-real-save-tests` 5fcc66f, `v3-suspend-ds` 0752ab0, `v3-suspend-backup` 8e357ae |
| Battle | `v4-needle-accuracy` a1e5755, `v4-metal-equipment` 025228f, `v4-family-bonus` d2893c1, `v4-attack-buff` 71022a0, `v4-tension` 34d7123, `v4-psyche-up` 3971480, `v4-gone-targets` 4e6d99d |
| Formats and screen | `v4-item-names` df42ae9, `v3-map-marks` 48b5b98, `v3-map-scroll` 92b53cb |
| Skills and field | `j5-skill-points` 470483b + 41bbe75 (allocation, save `+0xF6`, Misc screen), `j5-talk-pivot-reload` e21e6b6 |
| Tooling, CI and docs | `dq9re-region-check` 0b64d85, `web-favicon` 71569ec, `j5-damage-handlers` 2d83815, `ci-cargo-deny` ce9422d, `docs-quickstart` e2d7c16, `k1-fast-test` bf8888e |

## Limits recorded, not hidden

- **Suspend save**: the `--save` boot path still takes the normal slot first (documented divergence); the
  Web page keeps its uploaded bytes; the DS's story-word refresh (19.2.1 vs 19.3.1) and the corrupted-log
  refusals (codes 4, 6, 7) are not modelled.
- **Creation**: the 3D preview page, page 2's face offset and the original keyboard layout stay unknown.
- **Battle**: B13 (tension at 100) is not portable; Egg On/action `0xDB` stop at reach 8; the acting-unit
  redirect is unreachable; action `0x61`'s second blow, the combo gate's second bit and the 66 damage
  handlers (now **inventoried**, `j5-damage-handlers`) stay refused.
- **Map screen**: marks place sprites, never a marker tile; draw modes 1 and 3 are not modelled.
- **Companions, church, balloons**: scene formation, an airborne follower's angle, the state-2 mirror, the
  Confession's trigger `0xC`, and a real balloon line stay open.
- **Skill panel**: the member picker, stylus, Yes/No prompts and the extras' source are unmodelled; the
  walk reconciles the demo save (135/142/151/135 owned) and every extra is listed.
- **Test loop**: `app::auto::tests::after_a_defeat` is the wall (~22.6 s warm) on two NavGrid probes (#61);
  a cold cache adds one 256 MiB ROM copy per headless test (#62).

## Next

(1) J5: the bank (#21, running), tactics (#18), shops beyond Angel Falls, vocations and party management;
(2) the test-loop follow-ups #61/#62; (3) the user's recorded hand-played run and the browser pass;
(4) more original references and the remaining `re/*.md` unknowns.
Pages deploys on each push to `main`; evidence stays local under `build/evidence/<batch>/`.
