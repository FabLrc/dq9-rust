# Battle kernel: generators, draw order, damage

Implementation: `crates/dq9-core/src/battle.rs` and `battle/` (`random`, `model`, `damage`,
`resolve`, `monster` for the kernel; `setup`, `round`, `ai`, `end` for the whole battle, see "The
battle's flow"). Tests: `battle/tests.rs` and `battle/flow_tests.rs` (unit), `tests/battle_oracle.rs`
(differential, fixtures `tests/data/battle_oracle_{primitives,actions}.txt`) and
`tests/battle_rom.rs` (whole battles on the ROM).

Sources, in the order of `AGENTS.md`: the USA decompilation (DQIX/dqix-decomp, commit
`b5c617aa3113a57baba07465ede3be7a0be5328f`, Unlicense: `src/Util/Random.cpp`,
`src/Combat/Main/{BasicAttackCalculation,CritRateCalculation,TensionBonusCalculation}.cpp`,
`src/Combat/Overlay_24/GetAttackBaseDamage.cpp`); the DQIX formats wiki, pages
*Battle-Resolution*, *Actions*, *Ability-Handlers*, *Battle-AI*, *Battle-Weight-Tables*,
*Monsters* (facts only, not copied); Ghidra on the European ROM
(`scripts/ghidra-query.ps1`; the batch's excerpts are in
`build/evidence/j4-battle-actions/ghidra-{handlers,helpers,kinds,status,status3}.txt`); DQIX/BattleEmulator (MIT, commit
`6c4ad874d1c84579690c22c16efc58c945a6b218`) as the differential oracle.

Cross-check, added 2026-11-17: the [DQ9 Encyclopedia](https://dq9encyclopedia.com/en/guide/battle-the-games-formulas)
states the multiplication order (tension, caps, critical, element, weapon family, guard,
multi-target falloff), the metal rules, the coup-de-grâce thresholds, the enrage triggers, the
front/back-line and grudge target weights and the 21 "wants" of the companion tactics, each
block citing the function that implements it (overlay addresses as they are, ARM9 ones in USA).
No license: facts only, never copied, and **[hypothesis]** here until re-checked on our ROM or
in the cited function (`external-resources.md`).

Audited 2026-11-17 in [`encyclopedia-audit.md`](encyclopedia-audit.md), function by function. The
verdicts that touch this note: the multiplication order **agrees** except the cap's place in the
page's list — `ov_024::021e6a90` truncates once and clamps `+0x1C` bits 0–13 last, as this note
already read. The coup-de-grâce thresholds and the enrage triggers (`ov_024::021eb08c`) are
**not implemented** (refused or absent), so nothing diverges silently; the companion tactics are
modelled in part by `j5-tactics` (below, "The companions' tactics"); the
metal rules **agree** and are modelled (`v4-metal-rules`, below, "The metal body"), and so does
the family bonus, modelled by `v4-family-bonus` (below, "The weapon's killer bonus"); the
several-target falloff **agrees** on the rank rule and the twelve records, but the page's order
is not the code's — the factor multiplies the base amount before `CalculateFinalDamage`
(`v4-multitarget-falloff`, below, "The several-target falloff"). The rules
the audit found **differing** are now modelled: the two buff wear-off
chance arrays — `ov_000::0215858c` reads one for dazzle (`0x02158d6c`) and one for defence and
agility (`0x02158d68`, four bytes earlier), indexed by the decremented count (`j4-audit-fixes`,
`ed0974b`; below, "Statuses' run-down") — and the grudge weights (`j4-grudge-enrage`, `4e0a0ed`;
below, "Monster AI"). Flight's species 38–40 refusal is modelled too (`ed0974b`; below, "Flight").
Enrage itself is read but not modelled, and no chapter-2 fight carries a trigger (below, "Enrage").

**Addresses.** EU first, USA in brackets where the ARM9 module shifts them (`AGENTS.md`: USA
`0x0200F3B8..0x0200FB20` is +`0x8`, `0x0200FB20..0x020EEBD0` is +`0x10`); overlays are identical.

## Scope of the kernel

One action, of a party member or a monster, on any number of targets: the plain Attack, the
damage and healing spells of chapter 2 (kind 1 and kind 2), the attack level of Oomph and Blunt
(kind 3), the stat changes of Buff and Accelerate (kinds 4 and 5), the tension rise (kind 15),
Dazzle (kind 19), Weird Dance's MP damage (kind 57), a call for backup (kind 12), a kind-0 action
and the monsters' Flee `0xE1`. The accuracy roll models an
action whose accuracy stands at 100 and a monster's scaling accuracy with the dazzle die of
eight, the guard level and the dazzle flag, and the twelve several-target records lose damage by
the target's rank (below, "The several-target falloff"); a plain Attack's reach and that falloff
come from the worn weapon's `itembtlprm` `+0x00` bits 0–1 (`docs/re/item.md`, "The weapon's
reach"), both in the command's target list and in the kernel. Everything else is **refused
before any draw** with `Unsupported`: damage handlers 1..66 (inventoried in "The damage handlers
past slot 0" below), riders other than the kind-1 instant-death rider 20, a party
member's scaling
accuracy, a tension level above 4, a guard level above 3, a trait `0x11d` critical, an
elemental weapon, the accuracy die of four, reach 6 and 7, and the actions the code
singles out by number (`0x1B`, `0x48`, `0x70`, `0xAF`, `0x79`, `0x395`, `0x1FF`, `0x200`, `0x20B`,
`0x20C`). Reach 8 is modelled now as one ally (below, "Reach 8: one ally"). Tension is modelled
(below, "Tension") — its multiplier, its flat bonus, the maximum's half, the rise (kind 15) and
the spend.
A metal body is not refused any more: its rules are below. Metal Slash `0x40`, Metalicker `0x7E`
and Quadraslash `0x205` are refused by the damage handler they carry; Needle Shot `0x82` is
modelled, its rider 20 being the instant-death effect modelled in "The metal body". The
chapter 2 actions and handlers are below.

## Generators

Both are `struct Random` (`src/Util/Random.cpp`): `state = state × 0x5D588B656C078965 +
0x269EC3` (64-bit), the draw its top 32 bits **after** the step.

| function | EU (USA) | kernel |
|---|---|---|
| `NextRandom` | `0x020742d0` (`0x020742c0`) | `Random::next_u32` |
| `NextRandomMax` | `0x0207430c` (`0x020742fc`) | `Random::next_max`: `max ≤ 0` returns 0 **without drawing**; `(int)((float)max × float01)` held below `max` |
| `NextRandomFloat01` | `0x0207435c` (`0x0207434c`) | `Random::next_float01`: `(float)(draw / (double)0xFFFFFFFF)`, so the largest draw is exactly 1.0 |
| `NextRandomFloatBetween` | `0x02074398` (`0x02074388`) | `Random::next_float_between`: `(max − min) × float01 + min` in `f32` |
| `GetBTRandom` (world's) | `0x020741e0` (`0x020741d0`) | not a global: the caller owns a second `Random` |
| `rand` (C library) | `0x02003d14` | `CRand`: `seed × 0x41C64E6D + 0x3039`, draw bits 16–30. Drops and the surprise roll |

Checked on the **European** ROM (Ghidra decompilation of the four `NextRandom*` functions,
`build/evidence/j4-battle-kernel/ghidra-prims.txt`): the 64-bit multiply-add on the state words;
`NextRandomMax` does `_fflt(max)`, `_fmul`, `_ffix`; `NextRandomFloat01` converts the draw with
`_dfltu`, divides by the double `4294967295.0` (`0x41EFFFFFFFE00000`) and narrows with `_d2f`;
`FloatBetween` is `_fsub`, `_fmul`, `_fadd`. The USA decompilation and the European code agree
on every one: **fact**.

Which generator feeds what: the battle's is seeded when the battle is made and every roll of
`ResolveAction` takes it; the world's is `GetBTRandom()` and gives a monster's HP. That the world's
generator is the one at `0x02108ddc` seeded at `0x0200f540` is the wiki's USA reading, **not**
checked on EU (**[hypothesis]**); `func_02089630` on EU does call `GetBTRandom` (`0x020741e0`)
before the HP draw, which is what the kernel relies on.

### Float edges (unit tests)

- Critical threshold `(int)(100.0f × rate)` with `rate = CalculateCritRate`: deftness 159 gives
  **208**, not 209. Counting the deftness values 150..=999 where the threshold differs from
  `200 + (deftness − 150)`: **151** of 850, exactly the wiki's count.
- `deftness − 150` goes through a `short` (the decompilation notes the 16-bit shifts), held at 0.
- `NextRandomMax(n)` in whole numbers `(top × n) >> 32` differs from the float form about once
  in 4000 draws at `n = 10000` (wiki, USA); the kernel uses the float form, the oracle vectors
  below pin it (`next`/`max` rows, 50 seeds × 64 draws each).

## The monster's HP

`InitMonsterBattleStatus` (`func_02089630`, EU `0x02089640`, USA `0x02089630`), decompiled on EU:
when its third argument is 0, `HP = (uint)(0.5f + (float)table_HP × NextRandomFloatBetween(
GetBTRandom(), 0.8f, 1.0f))` (`_ffixu`), else the table's HP; the result is both current and
maximum HP. `init_monster_hp(world, table_hp, set_battle)`. **[hypothesis]**: the third argument
is "a scripted battle" (the wiki reads the setup's `+0x0C` ≠ −1); the kernel only takes a bool.

## Order of draws of one action — `ResolveAction`

`func_ov024_021eb5d0`, `ov_024::021eb5d0` (EU = USA; in `re/functions.txt`). The kernel's
`resolve_action` draws, for the modelled subset:

1. **Before any target**, once, if the reach is All (3) or Group (4) and `+0x1C` bits 14–18 are
   0 (`ov_024::021ea4d0`, `021ea500`): the critical roll.
2. **Per target**: `NextRandomMax(100)` (the die, kept at `[battle + 0x8e6e]`, never read here);
   the critical roll if it was not rolled once; the evasion roll if `+0x10` bit 5; the block roll
   if bit 6 **and the blow was not dodged**; the accuracy roll always; then, if it landed, the
   amount (`GetAttackBaseDamage`, also for a dodged or blocked blow), the several-target falloff
   of the target's rank (no draw), `CalculateFinalDamage`
   (critical's draw, coin), and for a kind-1 blow that dealt damage with `+0x10` bit 11 the wake
   roll `NextRandomMax(100)`.

| roll | function EU (USA) | kernel |
|---|---|---|
| critical | `ov_000::02156cc4`: always-critical (`+0x08` bit 29) returns 1 with no draw, else `NextRandomMax(10000) < (int)(100.0f × rate)` | `roll_critical` |
| party rate | `CalculateCritRate` `0x020747b4` (`0x020747a4`): `(1/hits) × skill × (2.0 + 0.01 × max(0, deft − 150) + accessory + book)`, skill = `+0x14` bits 21–27 / 100 | `calculate_crit_rate` |
| monster rate | `func_020748f8` `0x02074908`: literal zero; the draw is spent | `critical_rate` |
| evasion | `ov_000::02156f98`: `NextRandomMax(100) < (int)rate`, rate **truncated** | `roll_evasion` |
| block | `ov_000::02156e30`: `(float)NextRandomMax(100) < rate`, rate **not** truncated | `roll_block` |
| accuracy | `ov_000::02156648`: draws `NextRandomMax(100)` before anything is compared; for the actions modelled accuracy stands at 100 | `STANDING_ACCURACY` |
| amount | `GetAttackBaseDamage` `ov_024::021e7bc0` | `damage::base_amount` |
| several targets | `func_02074948` (EU `0x02074958`, table `0x020e88e0`), called from `ResolveAction` `0x021ec6ec` | `resolve::falloff_factor` |
| final | `CalculateFinalDamage` `ov_024::021e6a90` | `resolve::final_amount` |

Evasion and block rates, resistances and the party's rates are **inputs** (`Fighter`): how a
party member's come from equipment, and a monster's from its record grade (`0, 2, 4, 8, 25`,
`grade_rate`), belongs to the readers of the next wave.

### Amount

- **Blow** (no range): `RoundUp(attack × multiplier)` → `CalculatePhysicalDamage` (`0x020744d0`
  EU, `0x020744c0` USA): `d = (attack − defence/2)/2`, nothing if not above 0; above
  `attack/16`: `d += between(−d/16, d/16)` then `d += between(−1, 1)`; else
  `d = between(0, attack/16)`. EU decompilation read: same operations in the same order
  (`ghidra-prims.txt`).
- **Range**: monster `mon ± spread` (1 draw); party with a scaling number
  `(int)((stat − lo) × ((max − min)/(hi − lo))) + min` between `lo` and `hi`, then the spread's
  draw (1 draw); party without a scaling number: one draw between the least and the most, then
  the spread's (2 draws). **[hypothesis]**: where the truncations fall for the 2-draw arm. The
  oracle does not exercise it (Heal's mending is below `lo`).

### The several-target falloff (`ResolveAction`, `0x021ec6ec`; batch `v4-multitarget-falloff`)

An action carrying `+0x10` bit 17 (`Action::multi_target_falloff`, `actdt` `weakens`) loses damage
by the target's **rank**: `×1, ×0.8, ×0.6, ×0.4, ×0.2`.

- **The twelve records** (EU `actdt_a_en.nat` / `actdt_b_en.nat`, counted by
  `tests/battle_rom.rs::the_twelve_records_carry_the_falloff_and_no_others_do` over both tables
  and by `build/evidence/v4-multitarget-falloff/twelve.txt` over the extracted members):
  **1, 2, 223, 224** (the four `Attack` records — the group/all weapon's), **86** Lashings of
  Love, **87** Hit the Hay, **91** Serpent's Bite, **94** Party Pooper, **113** Axes of Evil,
  **121** Crosscutter Throw, **123** Ooze Bruiser and **126** Metalicker. No other record of the
  681 carries the bit; the encyclopedia's "12 actions only" is thereby a **fact**. The four spells
  of the oracle's 306 vectors (Crack, Crackle, Woosh, Heal) do not carry it, and the Attack
  vectors pass one target, so the vectors cannot move (`actions_match_battle_emulator` still
  green).
- **The rank** is the target's index in `ResolveAction`'s own loop (`0x021ebe30` sets the
  counter to 0, `0x021ebe88` is the loop head, `0x021ed0f8` the only write, `add r7, r7, #1`,
  `0x021ed108` the test): `iVar29`, the counter over the settled target list (`local_1c4`), whose
  index is read for the falloff as `lsl/asr #24` — `(char)rank`. Every in-body exit reaches the
  increment, so a skipped target still advances the rank; the first target is rank 0. It is
  **not** the target's index in the battle (that value is read separately and passed to
  `CalculateFinalDamage`), its distance, or its agility; the order is the caller's settled target
  list. A rank of 128 or more would sign-wrap and clamp to 1.0, which the target count's byte
  makes unreachable.
- **The table and its cap.** `func_02074948` (EU `0x02074958`, USA `0x02074948`) is
  `if (rank < 0) rank = 0; if (rank > 4) rank = 4; return table[rank];`, the table
  `0x020e88e0` = `1.0, 0.8, 0.6, 0.4, 0.2` as `f32` (read from `arm9.bin`; the disassembly of the
  clamp is `cmp r0,#0 / movlt r0,#0 / cmp r0,#4 / movgt r0,#4 / ldr r0,[r1,r0,lsl #2]`). A sixth
  target and every later one keep **0.2** (`resolve::FALLOFF_TABLE`, `falloff_factor`).
- **The gate** (`0x021ec644`–`0x021ec730`). The block is entered when
  `action + 0x10 & 0x20000` is set. For the two plain Attack records **1 and 2** only
  (`0x021ec658`–`0x021ec66c`), it is then narrowed to a **party** attacker — the test is the
  attacker **index** `0 <= local_206 <= 3`, and a monster gets `false` (`0x021ec6d0`). The worn
  weapon's `itembtlprm` `+0x00` (the record `func_ov017_021b3780` copies to the character's
  `+0x2F4`, the first slot being the weapon) keeps the factor on when **bit 1** is set, and
  otherwise keeps it only when **bit 0** is set (`0x021ec6b0`–`0x021ec6c8`, i.e. bit 0 | bit 1).
  Those two bits are the weapon's **reach** (`docs/re/item.md`, "The weapon's reach"; batch
  `v4-party-weapon-strikes`): bit 0 a group, bit 1 everyone, neither one target. `Character::fighter`
  maps them onto `Fighter::weapon_reach` from the equipped weapon alone, and `falloff_applies`
  reads `weapon_reach != WeaponReach::One` for records 1 and 2, so a whip's Attack weakens
  across its group, a boomerang's across everyone, and the copper sword's does not. Actions
  **223 and 224** are not in the gate's `1 | 2` test and always fall off.
- **The target list** (`func_ov000_021540fc`, `0x021540fc`; `func_ov000_02171ffc`,
  `0x02171ffc`). The same two bits turn the reach-5 attack into 4 or 3 there: the chosen
  monster's group, or every monster, is exactly what `Battle::party_targets` builds (with neither
  bit the command keeps its one chosen target), and the list stops at **eight**
  (`func_ov000_0215eb1c`, `0x0215eb1c`: `if (iVar8 == param_3) return iVar8;` with `param_3 = 8`).
  The effect builder `func_ov024_021fb490` reads them too (its second application site, below),
  and so does `CalculateFinalDamage`'s critical switch (`0x021e6dfc`–`0x021e6e28`, above).
- **The application point.** It multiplies `local_284` — the base amount after
  `GetAttackBaseDamage` and the damage handler (`func_ov024_021da55c`) — **before**
  `CalculateFinalDamage`: `local_284 = _ffix(_fmul(_fflt(local_284), factor))`. So it precedes
  the critical, the resistance, the weapon's family bonus, the guard, the coin, the metal rules,
  the combo and the cap; the page's list puts it seventh, but that is the order of the factors,
  not of the code. The product goes through **one truncation** there (`_ffix`, `0x021ec704`, a
  truncation toward zero), and the value reaches `CalculateFinalDamage` as
  `(uint)local_284 & 0xffff`. Two refinements: action `0x79` (121) takes a further `×0.8`
  (`_fmul` of `0x3f4ccccd`) inside the same block at `0x021ec70c`–`0x021ec738`, so its amount is
  `trunc(trunc(base·rank)·0.8)` — the kernel refuses `0x79` (`Unsupported::ActionNumber`), so the
  model does not carry it; and the `0x70`/`0x48` clamp sits between the handler and the factor on
  those records, which the kernel refuses too.
- **The second application site.** `func_ov024_021fb490` (`0x021fb740`–`0x021fb764`, the
  effect/display builder) applies the same table on a **float** (`_fmul` only, no `_ffix`, no
  16-bit mask), gated by `+0x10` bit 17 and `reach != 2`, and its counter increments **only when
  it applies**. It queues per-target records; it changes no HP and is not modelled.
- **Rounding**: `21 × 0.8 = 16.8 → 16`; `27 × 0.8 = 21.6 → 21`, then a resistance of 0.75 gives
  `15.75 → 15` (a factor applied after the resistance would give 16). No draw.
- **The combo actions.** The four Attack records (1, 2, 223, 224) also chain a combo (`+0x2C` bit
  27), as do 108 other records (112 of the 681 `actdt_a`+`actdt_b` carry it: the attack spells,
  the weapon skills, the Frizz family; Heal 30, Crackle 16 and Woosh 18 do not). The battle's flow
  refuses a chaining action against several targets (`Battle::step_combo`,
  `Unsupported::ComboMultiTarget`: the kernel carries one combo counter per action). That refusal
  is kept; the other eight records of the falloff do not chain and resolve through the flow. The
  kernel resolves all twelve.
- **The combo gate is bit 27 alone, floored at 1.0.** `CalculateFinalDamage`'s arm is
  `ov_024::021e7a8c`–`0x021e7aa8` (EU): `ldr r0,[r8,#0x2c]` (r8 is the action record, `mov r8,r3`
  at `0x021e6aa4`) / `mov r0,r0,lsl #4` / `movs r0,r0,lsr #31` / `beq reset` — bit 27 and nothing
  else — then `bl _fgeq(damage,1.0)` / `bcc reset`. Both failures call `func_ov000_0215cd80`,
  which zeroes `+0x8e82`, `+0x8e83`, `+0x8e52` and `+0x8e58` (side, count, action, source). The
  raw words are `e598002c e1a00200
  e1b00fa0 0a00001f | e1a00006 e3a015fe ebf8912f 3a00001b`
  (`build/evidence/battle-combo-gate/combo-gate-bytes.txt`). The decompiler's second condition,
  `bVar20 = ((word_2c >> 24) & 0xf) >> 2 & 1` (bit 26) at `ov_024.c:10309`, is a misreading of
  the `lsl #4`/`lsr #31` pair: no action record carries bit 26 (0 of the 681,
  `action-bits.txt`), and no game function writes `0x4000000` into an action record. There is no
  second gate and nothing to refuse. Tests:
  `battle/tests.rs::the_combo_table_needs_a_damage_of_at_least_one` (a 1-damage blow halved by
  Defend stays 0 at the third step; 2 halved is exactly 1.0 and takes the table) and
  `tests/battle_rom.rs::the_combo_gate_reads_bit_27_alone_on_every_record` (681 records, 0 with
  bit 26, 112 with bit 27).

Tests: `battle/tests.rs` `the_falloff_follows_the_target_lists_order` (guard levels 2, 0, 1 in
that list order → 10, 80, 30), `two_and_three_targets_take_one_four_fifths_and_three_fifths`,
`the_rank_holds_at_the_tables_fifth_entry` (seven targets → `100 80 60 40 20 20 20`),
`the_rank_factor_truncates_the_base_before_the_final_damage`,
`the_plain_attack_takes_its_falloff_from_the_weapon` (1 keeps 100/100, 2 with a group weapon
100/80 and with everyone 100/80, 1 with a group weapon 100/80/60, a monster's 1 keeps 100/100,
223 weakens), `a_group_weapon_widens_the_party_attacks_target_list` (the flow: 100/80/60 through
`Battle::round`, 100 with no group weapon), and the real-ROM tests above, which resolve
Party Pooper (94) against three monsters: rank 0's amount equals the single-target amount of the
same seed, the next two fall in the 148–170 and 111–127 bands around 0.8 and 0.6 of the
186–213 base. `the_flow_resolves_a_weakening_group_action_on_three_monsters` runs the same record
through `Battle::round` against a group of three slimes and reads the three amounts in 94–106,
75–84 and 56–63 around a 100 base. `the_several_target_weapons_set_the_reach_from_the_rom` and
`a_whip_weakens_across_a_group_and_a_sword_does_not` pin the 42 weapon ids and resolve the
table's own record 1 with a whip (186–213, 148–170, 111–127 around a 400 attack) and with the
copper sword (three full amounts).
`a_group_weapon_gives_the_plain_attacks_critical_the_damage_multiplier` reads the critical
switch (120 with no reach, 150–200 with one) and `the_party_target_list_holds_at_most_eight`
the list's cap. Evidence: `build/evidence/v4-multitarget-falloff/` and
`build/evidence/v4-party-weapon-strikes/`.

**The chapter-2 route cannot move.** Its ways are actions 1, 9, 41, 45, 59, 225, 236, 243, 323,
344, 364, 366 and 546 (`chapter_two_coverage_lists_what_the_kernel_and_the_ai_resolve`,
`chapter-two-coverage.log`); the only one of the twelve is 1, whose party use is disarmed by the
hero's single-target weapon (no reach bit) and whose monster use is excluded outright — and the
pilot fights with one hero, so no action has a second target. The hero's copper sword 20004
carries neither reach bit, so even a second target would not weaken. Parity stays 2/2
(`parity.log`).

### Final damage (`ov_024::021e6a90`), EU decompilation read

Order read in `build/evidence/j4-battle-kernel/ghidra-final-damage.txt` and re-read on the EU
decompilation for this batch (`build/evidence/v4-metal-rules/final-damage.c`): tension multiply
and flat bonus at the head (below, "Tension") → critical → `× GetResistance(element)` (`_fmul`,
line 182, float) → **the weapon's element** (`× GetResistance(weapon)`,
`0x021e6f30`–`0x021e6f88`, float; below, "The weapon's element") →
**the weapon's killer bonus by the target's family** (party attacker, `+0x10` bit 18; the twelve
`_fmul` at lines 300–365, below) → block and dodge zero it → the poison needle's `1.0` →
**the metal body's zeroing** → **coin**
`NextRandomMax(2)` (line 529) when the damage is not above 0, the target was not blocked or
dodged, the action is not `0x1B`/`0x48`/`0x70` and the target's resistances to the action's
element and to the weapon's are above 0 → **Metal Slash's `1 + random(2)`** → **the `+1` weapon** → **tension again
on a metal body** (`0x021e79d0`) → **a target at the maximum's half** (`0x021e7a58`) → guard
(modelled as the guard level, above) → combo table (`0x021fe778`, `1.0 1.2 1.5 2.0`, counter
held to 3, line 574–587; applied only when `+0x2C` bit 27 is set **and** the damage is at least
1.0, `0x021e7a8c`–`0x021e7aa8`) →
`_ffix` **once** (line 594) → cap `+0x1C` bits 0–13 (0 = none).

- **Critical**: the greatest of `1.2 × damage` and `CalculateCriticalDamage` (`func_02074838`, EU
  `0x02074848`); for action 1 (and `0xDB`, `0x1F9`) the latter is the attacker's attack power ×
  `between(0.95, 1.05)` **while the worn weapon names no reach**, and the damage as it came ×
  `between(1.5, 2.0)` once the weapon record's `+0x00` bits 0–1 are set (`0x021e6dfc`–
  `0x021e6e28`: the attack-power arm is the `if (iVar10 != 0)` block's default, and either bit
  clears its mode byte and replaces its number with the incoming amount; the third floor,
  `float(param_5)`, is cleared too). Every other action is `damage × between(1.5, 2.0)`. One
  draw either way.
- **A resistance stays a float.** A blow of 1 against a resistance of 50 is 0.5: no coin, `_ffix`
  gives 0 (unit test).
- **Heal** (kind 2) goes through the same function: a critical heal multiplies by
  `between(1.5, 2.0)`; the combo bit is not set on it.
- **Fullheal is a kind-handler override, not another range.** The European action 33 has
  range 0, kind 2, cost 24 and no damage handler. `ov_024::021db3a4` (the heal handler,
  also identified by the wiki's [Ability-Handlers](https://github.com/DQIX/wiki/blob/main/Ability-Handlers.md))
  replaces its incoming amount with the target's maximum HP for action `0x21` (33) or
  `0x310` (784), then passes it to `ov_000::0215a16c`, which holds HP under that maximum.
  The normal base/final amount calculations and their draws have already happened.
  `resolve_action` applies this override at the kind-2 application boundary; changing every
  range-0 action to a new "full heal" amount would incorrectly skip those draws.
  Action 784 is Omniheal with MP cost 128: that cost remains explicitly unsupported, so
  this correction does not claim Omniheal support or model its MP policy.

  Checked on the EU ROM with the existing `dq9re action` command and Ghidra; local evidence
  `build/evidence/j4-full-heal/ghidra-heal-kind.txt` (`69b5515a8fed`),
  `ghidra-apply-hp.txt` (`5ab254622c18`), `action-records.txt` (`69fee1fd0d7e`).
  The permanent ROM regression failed before (HP 37 → 41 rather than 321) and passes after,
  at defence 0 and 999 while retaining the respective five/four ordinary draws:
  `before.log` (`075bff88690d`), `after.log` (`cbbe8c54de72`).
  A throwaway executable exercised the real `Battle::round` consumer with a synthetic
  wounded party and ROM-backed skill/monster data: HP 37 → 321 and MP 40 → 16
  (`smoke.log`, `2d4fc32e2122`). It was removed after the run; this is not a continuous
  chapter-route or interactive UI claim. No new function is marked ported: the handler's
  other state/message work is still partial.

### Tension (batch `v4-tension`)

The encyclopedia's B12 and B13, read on the EU decompilation (`build/evidence/v4-tension/`
`tension-decomp.c` `895602431d1b`, `final-damage-head.c` `3e62ab90fae9`,
`final-damage-metal-and-half.c` `15faee24a591`, `tension-spend.c` `edff6b8a16db`,
`status-immunity-gates.c` `8f68e645b8a0`) and on the ARM9 (`tension-table.txt`
`8c03003aca64`).

**The levels.** `[status + 0x24]` holds a level 0 to 4 — not a number 0 to 100: levels 1–3 set
the status word's `0x800000` (`func_02088220`), level 4 sets `0x1000000` (`func_02088150`, the
"maximum" the game shows as 100). `ResetBattleStatus` (`0x020891cc`) zeroes it. The port keeps
the level alone (`Fighter::tension_level`, `Status::tension_level`) and treats 4 as the maximum.

**The table.** `func_02074738` (`0x02074748`) reads `float[level × 2 + side]` at `0x020e8908`
(the USA table is `0x020e88f8`), side 0 the party and 1 the monsters; a level past four returns
`1.0` (`_fls`'s carry test). Read on the ROM (five levels each, `the_tension_table_is_the_roms`):

| level | party | monster |
|---|---|---|
| 0 | 1.0 | 1.0 |
| 1 | 1.5 | 1.3 |
| 2 | 2.5 | 2.0 |
| 3 | 4.0 | 3.0 |
| 4 | 6.0 | 4.5 |

**What it does to damage.** At the head of `CalculateFinalDamage`
(`0x021e6b9c`–`0x021e6d18`), in single precision, when the action carries `+0x10` bit 13 and the
dealer holds tension (`func_ov024_021da998`, `0x800000`):

```
d1 = d0 × m[level][dealer is a monster]              ; func_02074738
d2 = d1 + (1 + (float)(dealerLevel / 10)) × level    ; CalculateTensionBonus, 0x02074774
```

- **The flat bonus is the dealer's level's**, not the target's: a whole-number division, so
  dealer levels 10 to 19 all give 2. A party member's level is the table at `+0x16c` indexed by
  the live vocation (`0x021e6d0c`); a monster's is `mon_data` `+0x0A` bits 0–6 through
  `func_ov000_02159dbc`. The port reads `Fighter::level`: `BattleSetup` fills a monster's from
  the name record, and **`Character::fighter` fills a party fighter's from the member's live
  level** — the record's `+0x16c` entry for the current vocation at `+0x950`, the same value
  the save's thirteen level bytes hold (`PartyMember_LoadRecord`, `docs/re/party.md`), read
  since `v4-party-level`. `the_flat_bonus_reads_the_party_level_the_record_carries` pins the
  table's whole-number division at levels 1, 19, 20 and 30 through that construction path;
  `party.rs::a_party_fighter_carries_its_level` pins the value and that another vocation's
  level does not answer; `battle_rom.rs::the_demo_save_party_levels_reach_the_fighters` reads
  the demo save's four members (**91, 78, 81, 81** on `build/sav/demo.sav`) through the same
  path. The table read on the ROM and the constructor diff are
  `build/evidence/v4-party-level/tension-table.txt` (`fe39fe866f0f`) and
  `constructor.diff` (`00b68c8321ba`); the runs are `tests.log` (`abaf199900fc`).
- **Against a metal body the flat bonus is skipped** (`0x021e6cf8`), and after the metal body's
  1-or-2 the multiplier is applied a **second** time, without the bonus (`0x021e79d0`). A
  **critical** blow that works on metal has the head's multiply **undone** first (`0x021e6d1c`,
  the critical flag at `[ctx + 0xc]` bit 7), so it takes one multiplier, not two.
- **Only the critical's `1.2 ×` carries tension**: the plain Attack's floor (its attack power ×
  `between(0.95, 1.05)`, or the amount as it came with a group/everyone weapon) and the other
  actions' `damage × between(1.5, 2.0)` read the amount as it came, before the head
  (`pre_tension` in `final_amount`).
- **A target at the maximum takes half** a landed kind-1 amount (`0x021e7a58`,
  `func_ov024_021dd260` on the target), after the metal steps and before the combo.
- **The gate**: `+0x10` bit 13 on the action and `[ctx + 0x76]` clear — a blow the original
  redirected (a bounce, a counter) does not use its dealer's tension. The port models the bit
  (`Action::tension_applies`, from the record's `+0x10` bit 13) and clears the gate in the
  redirected path (`ResolveOptions::tension_allowed`), so a redirected action skips the
  tension multiply and does not spend the level.

**The spend.** Once, after the action's targets (`ResolveAction`'s tail,
`0x021ed48c`–`0x021ed564`): for an action that carries the bit, **whatever it came to** — a hit,
a miss (`0x021ec868`), a dodge, a block, 0 damage — the dealer's level and both bits are cleared
(`func_020881ac`, `func_02088234`), even for one that fell. Not by Defend, Psyche Up, the herbs
or the items (their records lack the bit). A blow the original redirected (a bounce) still marks
the spend in `CalculateFinalDamage`'s bounce arm before `0x021e6b9c`, before it skips the damage;
this port has no bounce. There is **no decay with the rounds**. The port reports the decision as
`ActionOutcome::tension_spent` and `Battle::resolve` clears `Status::tension_level`;
`resolve_action` itself reads its fighter and leaves the clearing to its caller.

**B13 — the immunity at the maximum.** The maximum is **not** a plain stat: five statuses test
the `0x1000000` flag (the port's `Status::tension_level == 4`) in their "may take it" predicate
and refuse a fighter at the maximum. All five are facts of the EU ARM9, each read in its
setter's gate:

| status | setter (bit) | gate |
|---|---|---|
| poison (`+0x14` bit 1) | `func_02088560` / `func_02088624` | `func_02088540` / `func_020885e0` |
| sleep (`+0x14` bit 4) | `func_02088338` | `func_0208830c` |
| confusion (`+0x14` bit 5) | `func_020883cc` | `func_020883ac` |
| paralysis (`+0x14` bit 3) | `func_0208826c` | `func_0208824c` |
| a lost turn (`+0x14` bit 19, `0x80000`) | `func_02088474` | `func_02088418` |

The gates are exact tests of `+0x14`: all five refuse a dead target (bit 0) and the maximum
(bit 24, `0x1000000`); `func_0208830c` (sleep) also refuses paralysis (bit 3), and
`func_02088418` (lost turn) also refuses bit 3 and the same source kind (`+0x22` bits 2–5);
`func_020885e0` further refuses an already envenomated target (`+0x22` bits 0–1 at 2). The lost
turn is the one exception pair: `func_02088418` tests its `param_3` action number against
`0x1FC`, otherwise replaces `param_4` with the literal at `0x02088480` (`0x20F`, 527) and tests
`param_3` against it — actions **508 Roaring Tirade** (`0x1FC`) and **527 Disco Tech** (`0x20F`,
also the literal at `0x02088504` in `func_02088474`), the "two abilities" of the encyclopedia,
the coups of `Ability-Handlers.md` § "The lost turn" (names from `actname.nat` and the records'
kind 10, rider 1). `func_02088474` clears guard, the old lost turn, `+0x14` bit 23 and the level
for any landing, and the maximum too for those two actions. **Modelled since the batch
`battle-statuses`** (below, "The five statuses"), pinned by the batch `battle-tension-immunity`:
`battle/round.rs::apply_kind` gates kinds 6 (both poisons), 8, 21, 24 and 10 on
`Status::tension_level == 4`, lets only action numbers `0x1FC` and `0x20F` through the lost-turn
gate, and leaves the other tension effects unchanged; `Unsupported::Tension` still refuses only
a level above 4. Reaching level 4 through the kind-15 rise clears both poisons (`func_02088150`:
`+0x14` bit 1 and `+0x22` bits 0–1). Tests: `b13_the_five_statuses_respect_the_tension_maximum`
(at 4 and 3 for all five statuses and both exceptions) and the real-ROM
`the_tension_maximum_resists_the_five_statuses_on_the_chapter_two_rom` (actions 271/54/566/272
and 92/508/527 on monster 23).

**The rise (batch `v4-psyche-up`).** The kind-15 handler is `ov_024::021dc93c`, the fifteenth
entry of the kind table whose base pointer is the word at `0x021ec3c0` (entry 15 = the handler,
read on the EU overlay: `build/evidence/v4-psyche-up/kind-table.txt`). `ResolveAction` calls it
once per target, after the accuracy roll and the amount, with the **landed** flag (the handler's
`param_7`, tested at `0x021dc990`); it reads the **target's** `[status + 0x24]` and writes it
back through `func_02088220` (EU `0x02088230`) or `func_02088150` (EU `0x02088160`).

- **The amount is the action's `+0x30` short** (`ldrsh r7, [r7, #0x30]`, `0x021dc9f4` and
  `0x021dcc7c`): a count of levels to **add** on four of the six records, the level to **reach**
  on the two the handler singles out by number (`0x021dc99c`–`0x021dc9b0`: `number + 0xfeaf`
  under 2, i.e. 0x151 and 0x152). The six EU records
  (`build/evidence/v4-psyche-up/kind15-records.txt`, parsed with
  `cargo dq9re gp2 data/prm/actdt_b.gp2`):

  | action | name | `+0x30` | reach | MP | opening | rule |
  |---|---|---|---|---|---|---|
  | 161 | Psyche Up | 1 | 1 (the actor) | 0 | 0x30 | adds one level |
  | 168 | Egg On | 1 | 8 (one ally) | 0 | 0x6B | adds one level |
  | 330 | — | 2 | 8 (one ally) | 0 | 0x6B | adds two |
  | 337 | — | 3 | 1 | 0 | 0x30 | **sets** the level to 3 |
  | 338 | — | 4 | 1 | 0 | 0x30 | **sets** the level to 4 (the maximum) |
  | 567 | — | 1 | 3 (everyone) | 0 | 0x19B | adds one to each target |

- **The cap is 4.** The adding loop is bounded by `4 − level` (`0x021dcc84`–`0x021dcc90`: it
  computes `level + step`, and when that passes 4 subtracts the overflow from the step), and the
  absolute branch holds its short under 4.
- **The gate: a die of two on the step to the maximum, and nothing before it.** Each added level
  goes through `func_02088208` (EU `0x02088218`, called at `0x021dcca0`): it sets `0x800000`
  and tail-calls `0x0208768c`, which adds one to `[status + 0x24]`; from level 3 only, it first
  draws `NextRandomMax(2)` and refuses unless the draw is 0 (`0x020876a4`–`0x020876d0`), so the
  step to 4 succeeds on a half. Reaching 4 sets `0x1000000` through `func_02088150` (EU
  `0x02088160`, `0x021dcba4`), gated by `func_0208810c` (`0x0208811c`); the added branch is
  entered only when `func_020881c4` (`0x020881d4`) allows it, and the absolute branch tests
  `func_0208810c`/`func_020881c4` too (`0x021dc9c4`, `0x021dc9e4`, `0x021dcc6c`). Those gates
  test status bits the port does not carry (bit 0, `0x10`, `0x80000`, bit 3), so only the die
  and the cap are modelled (**[unknown]** what they would change on a chapter-2 state). From 4
  the routine returns −1 with no draw.
- **No MP**: all six records have `+0x08` low byte 0.
- **The messages** (`+0x20`/`+0x24` staging, not modelled): the opening lines of the table
  above, one line per level reached — `0x31`–`0x33` in the absolute branch
  (`0x021dcaa4`–`0x021dcac0`) and `0x34` for the maximum (`0x021dcbb0`), the level itself in
  the adding branch (`func_ov024_021e8c48` at `0x021dccc0`) — and the records' failure line
  `0x1F` (`+0x24` bits 10–19 and 20–29).
- **The outcome**: a kind-15 action changes no HP and no MP (the amount `CalculateFinalDamage`
  computes is ignored), and carries no `+0x10` bit 13, so it neither uses nor spends tension.

The port reports the rise per target (`ActionOutcome::tension_rises`, `None` for another kind
or a miss) and `Battle::resolve` writes it to `Status::tension_level`; the next action carrying
`+0x10` bit 13 multiplies by it and clears it. The handler's messages, its status bits and the
`func_0208810c` gate are not modelled; Egg On 168 and 330 now take the ally their reach 8 names
(below, "Reach 8: one ally").

Tests (`battle/tests.rs`): `a_kind_fifteen_action_raises_the_level_by_its_step` (0→1, 1→2,
2→3, +2), `the_tension_rise_caps_at_four_and_only_the_step_to_it_draws` (0–2 add no draw; at 3
the die of two is read from the same pass and decides 4 or 3; 4 stays),
`the_two_absolute_kind_fifteen_actions_set_the_level` (0x151/0x152, including above and at the
target level, no draw),
`a_missed_kind_fifteen_action_raises_nothing`,
`a_rejected_kind_fifteen_action_raises_nothing` (MP 255, no target),
`the_risen_level_is_used_and_spent_by_the_next_blow`, and
`a_battle_raises_then_spends_the_hero_s_tension` (the whole round, then the spend). On the ROM,
`the_six_kind_fifteen_records_carry_the_rise_and_its_step` pins the six numbers, their reach
nibbles and their `+0x30` (1 on 161, 168 and 567; 2 on 330; 3 and 4 on 337/338), and that the
oracle's records (1, 2, 12, 16, 18, 30) are none kind 15.

### Reach 8: one ally (batch `battle-reach-8`)

Reach 8 (`actdt` `+0x14` bits 28–31, the `+0x17` high nibble) is a **target class**, not a
distance or a row selector: one creature on the caster's own side. Seven EU records carry it,
all with aim 2 (`+0x08` bits 8–9): 146 Whipping Boy, 168 Egg On, 183 H-Pathy, 184 M-Pathy, 219
(`0xDB`), 330 and 929. The kernel's `Reach` maps it to one target: the resolve loop reads the
reach only for the shared critical, and `func_ov024_021ea4d0` (`0x021ea4d0`) grants that to
reaches 3 and 4 alone. The side is the aim's, not the reach's.

- **The AI default pick** (`func_ov000_02154a04`, `0x02154a04`): aim 2 with reach 8 calls
  `func_ov000_02153d78` (`0x02153d78`), which builds the standing own-side list
  (`func_ov000_0215eb1c`), drops the caster's index, then draws `NextRandomMax(count)` over what
  is left (disassembly `0x02153df0`–`0x02153e28`); alone, the caster with no draw. Aim 2 with
  reach 2 (`func_ov000_02153d10`, `0x02153d10`) draws over the whole side, caster included.
- **The re-pick** (`func_ov000_02153f98`, `0x02153f98`): reach 8 filters the caster out of the
  candidate list and draws `NextRandomMax` on it; reach 2 draws over the whole side.
- **A party command** (`func_ov000_021540fc`, `0x021540fc`): aims 2 with reach 7 or 8 keeps the
  ally chosen at the command (`iVar7 + 2`), and `func_ov000_02153cc0` replaces a fallen one with
  the actor. `round.rs::party_targets` already modelled `(2, 2 | 7 | 8)`; reach 7 has no EU
  record.
- **The `0xDB` exception** (`ov_024::021e6a90`, `0x021e77a4`–`0x021e7820`): the metal body's
  zeroing tests `aim == 1 || number == 0xDB`, because `0xDB` is a kind-1 blow aimed at its own
  side. A non-critical blow on a metal body is set to 0 and the coin leaves 0 or 1.
- **Egg On's rise**: kind 15 with `+0x30` 1 (168) or 2 (330), so it raises the ally the reach
  names ("Tension" above). The other reach-8 kinds (13, 14 and 0) keep their own refusals or
  rules; the reach alone no longer stops any of them.
- **The ROM's users**: monsters 37, 51, 52 and 53 carry Egg On (53 also carries 330), and all
  four are AI mode 2 (`+0x10` bits 3–4), which the flow refuses before any target
  (`Unsupported::AiMode`); no way of this ROM therefore reaches the default pick with reach 8
  today. The AI arm is the original rule and is pinned by the unit test; the ROM test exercises
  the command path (a party action on the chosen ally). A scripted or later way would take the
  same rule unchanged.

Tests: `battle/tests.rs`
`reach_eight_picks_another_monster_with_one_draw_and_the_caster_alone_draws_nothing` (three
users: never the caster, both others over 64 seeds, one `NextRandomMax(2)` then
`func_ov000_0215fbe0`'s two draws; alone, the caster and no pick draw) and
`action_db_is_zeroed_against_a_metal_body_although_it_aims_at_its_own_side` (0 or 1 with the
coin's extra draw over 100 seeds); `tests/battle_rom.rs`
`the_reach_eight_records_are_one_ally_actions_and_egg_on_targets_the_other_monster` (the seven
records and their aim, `0xDB`'s record, the four mode-2 Egg On users, and a party Egg On raising
the chosen ally to level 1 while the caster stays at 0).

Tests (`battle/tests.rs`, `v4-tension`): `tension_multiplies_the_damage_and_adds_a_flat_bonus_by_side` (each
level by side, level 0 unchanged, no extra draw),
`the_tension_is_spent_by_the_action_that_uses_it` (a hit, a miss, the second action at 0),
`a_metal_body_takes_the_multiplier_twice_and_no_flat_bonus`,
`a_critical_metal_blow_undoes_the_head_multiply`,
`a_target_at_the_maximum_takes_half_a_kind_one_amount`, and
`a_battle_spends_the_hero_s_tension_once` (the whole round's status, twice).

**The chapter 2 route cannot move.** No chapter 2 way is kind 15 (the rise), which
`chapter_two_coverage_lists_what_the_kernel_and_the_ai_resolve` asserts, so no route battle
ever holds a level: every tension multiply is `×1.0`, every flat bonus `0` and every spend a
clear of 0. The plain Attack does carry `+0x10` bit 13 (asserted on the ROM), so the gate and
the spend path run on the route — with nothing to multiply. The 306 oracle vectors replay
actions 1, 2, 12, 16, 18 and 30, none of them kind 15 (pinned on the ROM), and the rise branch
is the only code path the batch adds, so the vectors cannot move. Parity stays 2/2.

### The weapon's killer bonus (`ov_024::021e6a90`, `0x021e7200`–`0x021e7494`)

`CalculateFinalDamage` multiplies a blow by the worn weapon's killer bonus for the **target's
monster family** (`docs/re/battle-data.md`, `mon_data` `+0x0A` bits 7–10). Read on the EU
decompilation (`build/evidence/v4-family-bonus/final-damage-family.txt`; decompilation lines
300–365 of `v4-metal-rules/final-damage.c`) and on the accessors' own code and literal pools
(`accessors.txt`):

1. **The gate.** `0 <= attacker < 4 && func_0200ff1c(gs, attacker) != 0 &&
   (action + 0x10 & 0x40000) != 0` — a **party** attacker and an action carrying `+0x10` bit 18
   (`Action::weapon_element`; the plain Attack carries it). A monster attacker never enters the
   branch.
2. **The twelve queries.** For `n = 1` to `12`: `func_02156068(battle, target, n, 0) != 0`
   (the target's record bits 7–10 equal `n`) → `damage = _fmul(damage, accessor(character))`.
   The accessors `func_02085968` … `func_02085888` read a **signed six-bit** field of the
   weapon's copied `itembtlprm` record (`char + 0x2F4`, its `+0x08`/`+0x0C`/`+0x10` — the twelve
   fields `docs/re/battle-data.md` names), convert it with `_fflt`, then `_fdiv` by the literal
   `0x41200000` (**10.0f**) at each accessor's pool in `arm9.bin`. The multiplier is therefore
   `tenths / 10.0` in single precision, and 10 is none.
3. **One multiply in practice.** The family field holds one value: bits 7–10 answer one `n`, or
   none — 0, 13, 14 and 15 answer no query at all (31 of the 438 name records hold 0, 111 hold
   13). Every step is `f32`; the single `_ffix` (line 594) truncates once, at the end, so a blow
   of 10 against eleven tenths deals 11.
4. **A party target cannot be boosted**: `func_02156068` answers 0 for a party index, so the loop
   body never runs. `Fighter::family` is 0 on a party fighter.
5. **The empty weapon slot** (`char + 0x2AC < 1`): all twelve accessors answer
   `movle r0, #0x3f800000` — **1.0f** — before reading their field (`0x02085984`–`0x0208598C`;
   the decompiled bodies render it as a bare `return`, `accessors.txt`). An unarmed party blow is
   therefore multiplied by exactly 1.0, which the port's default ten reproduces bit for bit
   (`Fighter::family_bonus = [10; 12]`).

Where the step sits: after the resistance multiplication **and the weapon's element**
(`0x021e6f30`–`0x021e6f88`, below), **before** the target's status multipliers (`0x021e7494`),
the needle and the metal zeroing. The port applies it at the same place
(`resolve::final_amount`), and it draws nothing, so no vector or route changes from its call
count.

**The pilot's route is unaffected, but not for the reason first assumed.** The new game's copper
sword 20004 is **not** all ten: its family-2 row is eleven (`item-rows.txt`). What keeps the
route's checkpoints in place is that no monster of the chapter-2 set answers family 2: the set
(F01 map 20001 and the Hexagon floors 7102–7104 through `encfld`/`encbtl`, plus set battles 2 and
26) answers families 0, 1, 3, 4, 5, 6, 7, 8, 9, 10 and 11, and the Hexagoon (set battle 2) is
family 1, whose row is ten. The hero is the only party member on the route. Both facts are pinned
by `tests/battle_rom.rs::chapter_two_coverage_lists_what_the_kernel_and_the_ai_resolve`.

Tests: `battle/tests.rs` — `the_weapon_family_bonus_multiplies_a_party_blow_by_its_tenths`
(ten/eleven/twelve/thirteen tenths and one tenth on a flat 10, the bonus drawing nothing) and
`the_weapon_family_bonus_needs_the_party_the_bit_and_the_target_family` (the bit-18 gate, a party
target, a monster attacker); `tests/battle_rom.rs::the_weapon_family_bonus_reads_the_rom_rows_and_the_monster_family`
(the copper sword's rows, the metal slime spear's eleven tenths against a family-1 monster of the
battle data — `boosted == (plain × 1.1) truncated` on every seed that is not a critical — and a
party target left alone). The 306 oracle vectors replay unchanged (no fighter there sets a family
or a weapon row; the default ten is an exact `× 1.0`).

Evidence (`build/evidence/v4-family-bonus/`): `final-damage-family.txt` (`6a4154f63ae5`),
`accessors.txt` (`558086c0be9a`), `item-rows.txt` (`d53a2aee9d3a`), `families.txt`
(`1edd40de85c9`), `challenger.md` (`7ef09a895177`), `verify-full.log` (`8e0b1cdef429`),
`route-long.log` (`8569516d0380`), `parity.log` (`b0ff7fac51e4`), `notes.md`
(`1d5f470d9904`).

### The weapon's element (`ov_024::021e6a90`, `0x021e6f30`–`0x021e6f88`; batch `battle-metal-element`)

A party attacker's blow on an action carrying `+0x10` bit 18 is multiplied by the target's
resistance to the **worn weapon's** element: `func_02085748` (`0x02085758`) reads bits 23–25 of
the copied `itembtlprm` record (`+0x00`; `docs/re/item.md`, "The weapon words"), and the pair
table at `0x021fe798` maps 1–7 to themselves and 0 to 8 (`[1,1] … [7,7] [8,0] 0xFF`). The
multiply is `_fmul` in single precision (`0x021e6f7c`, the resistance through `func_02156b38` at
`0x021e6f70`), after the action's own resistance (`0x021e6e8c`) and before the killer bonus
(`0x021e7200`). The next block (`0x021e6f8c`–`0x021e71b8`) computes the elemental-weakness arm
the port does not model and keeps the greater of the two (`0x021e71c0`–`0x021e71d8`); that arm
reads 0 when its status tests fail, so the product stands. The same element is the **coin's
second resistance** (`0x021e78a8`, beside the action's at `0x021e788c`): the coin fires only
when the target takes both. The single `_ffix` at the end (`0x021e7b28`) truncates the whole
chain once.

On the ROM, every metal body — monsters 3, 27, 76 and 181 — is whole (100) against elements 1
to 8 (`mon_btldata` `+0x6C`), so on a metal body the element is an exact `× 1.0` and the coin's
weapon test passes; the 306 oracle vectors set no weapon element (`Fighter::weapon_element` 0,
`resistance(0)` 1.0) and keep every resistance whole apart from Woosh's wind 75, so they cannot
move. Firespirit (monster 7) takes 50 against fire and 150 against ice.

Tests: `battle/tests.rs::the_weapon_element_multiplies_the_damage_by_the_targets_resistance`
(whole, half and 125% of a flat 41, the single truncation, a monster attacker, the coin's weapon
test on an immune target) and
`a_metal_body_takes_the_weapon_element_with_tension` (each element 0 to 7 on a whole metal body:
the old 0-or-1 coin and 0-or-6 at the maximum; an immune element skips the coin and leaves 0);
`tests/battle_rom.rs::the_weapon_element_reads_the_rom_rows_and_the_metal_bodies` (the fire and
ice records through `Character::fighter`, the four metal bodies whole against 1–8, a metal
slime battle with tension for both weapons, firespirit's half and 150%).

### The metal body (`ov_000::02156648`, `ov_024::021e6a90`)

The monster's metal flag is `mon_data_` record `+0x0A` bit 12, read by
`func_ov000_02156068(battle, index, 0, 1)` — the same accessor that answers bit 11 (a refused
fall) and bits 7–10 (the family); a party index never answers it. Facts, all read on the EU
decompilation and its disassembly (evidence `build/evidence/v4-metal-rules/accuracy.c`,
`final-damage.c`, `resolve-action.c`, `accuracy.asm`, `final-damage.asm`, `notes.md`):

1. **The miss, before any draw.** `RollAccuracy` (`ov_000::02156648`) leaves with 0 when the
   target is metal and the action does **not** carry `+0x10` bit 24 (`0x100_0000`). The miss
   comes before the accuracy's own `NextRandomMax(100)`, so such a blow costs its die, critical,
   evasion and block draws and then nothing: no accuracy die, no amount, no coin. The `!= 0x150`
   guard at the head of the function covers only its two **status** early misses (target `+0x18`
   bits `0x800`/`0x40`), not the metal branch — read in the assembly
   (`build/evidence/v4-metal-rules/accuracy.asm`: `cmp r1,#0x150; beq` jumps over the status
   blocks to `0x02156714`, and the metal test is the later `bl 0x02156068` at `0x021567ac`).
2. **The zeroing.** With `+0x10` bit 24 set and an action aimed at the opponents (`+0x08` bits
   8–9 at 1, else `0xDB`), a blow that is **not** a critical has its damage set to exactly 0
   unless the action is Quadraslash `0x205` or Needle Shot `0x82`. The coin that follows then
   makes it **0 or 1** — the encyclopedia's "the others deal 0 or 1" — and it is the only draw a
   metal body adds to an ordinary blow. The gate at `0x021e77a4`–`0x021e7820` in
   `final-damage.asm` is `IsMetalBody` → bit 24 → aim 1 or `0xDB` → not critical → number not
   `0x205`/`0x82` → not the needle → **damage = 0**; the coin is
   `damage <= 0 && !dodged && !blocked && number != 0x70/0x48/0x1B && both resistances > 0 && !(metal
   with bit 24 clear)`. Ghidra's decompilation of the same coin renders a `0x47 < number` bound
   that the assembly does not contain (there is only `cmp r0,#0x48` for the equality): the bound
   is a decompiler artefact, and the pinned action-1 data would read a plain Attack as 0 if it
   were real. `uRam021e7ba0` is read from the overlay at `0x021e7ba0` = **`0x205`**.
3. **A critical is not zeroed.** The staging byte's bit 7 (`[battle + 0xC] + 0x1C`, set by
   `ResolveAction` on a successful `RollCritical`) is the gate; the blow keeps
   `CalculateCriticalDamage`'s amount.
4. **Metal Slash `0x40` and Metalicker `0x7E`**, not critical, on a metal body: `1.0f +
   NextRandomMax(2)`, **after** the coin, so they spend the coin's draw and then their own — 1 or
   2.
5. **The `+1 against metal` weapon**: `func_02085128` tests **bit 4** of the `itembtlprm`
   `+0x00` word of the worn weapon — the record `func_ov017_021b3780` copies to the character's
   `+0x2F4` (`docs/re/item.md`, "The weapon words") — and adds `1.0` to a metal body's damage on
   a party blow carrying `+0x10` bit 18: with the coin it is 1 or 2. Seven of the table's 1,423
   records carry the bit: ids 20021–20023, 20119 and 20517–20519, all weapons, all element 8 —
   **metal slime sword, liquid metal sword, metal king sword, attribeaute, metal slime spear,
   liquid metal spear, metal king spear** (`v4-item-names`, from the tables' names block,
   `build/evidence/v4-item-names/names-check.txt`, `190849f11f35`; the flags from
   `build/evidence/v4-metal-equipment/item-flags.txt`, `6f15e467da33`). The other
   accessors of the same record read bits 5 to 7; their meaning is not established here.
6. **The poison needle**: `func_020851d8` tests **bit 10** of the same copied record (19057 is
   the one record of 1,423 that carries it, and it also holds bits 5 and 24; the accessor of bit
   5, `func_02085154`, clears bit 2 of the staging byte on an action carrying `+0x10` bit 19).
   On a party blow carrying `+0x10` bit 18 the damage is exactly `1.0`, and the dodge and block
   flags it caused are cleared — S5's "always deals 1 and cannot be dodged or blocked". Needle
   Shot `0x82` sets `1.0` by its **number** instead (the next paragraph), before the metal
   rules, and is exempt from the zeroing. The needle's `1.0` and the zeroing's `0` are both
   overwritten by nothing that follows, except the combo table.
   **Needle Shot's own `1.0`** is at `0x021e7688`–`0x021e769c`, between the guard factor
   (`0x021e75f0`–`0x021e7618`) and the bit-18 block: the code tests action number `0x82`, reads
   the target's guard level at `[combatant + 0x138] + 0x21`, and when it is **not 3** writes
   `0x3f800000` (1.0) into the damage. It is an assignment, not a multiplier: levels 1 and 2
   (×0.5, ×0.1) are overwritten by the 1.0, while a full guard (level 3, ×0.0) keeps its 0 and
   leaves the coin below to give 0 or 1; the record's `+0x1C` cap of 1 holds every path to 1.
   The record carries rider `20` (`0x14`). **Rider 20 is an instant-death effect**, not a
   marker: the kind-1 handler (`ov_024::021da9e0`) dispatches it only on a clean hit (`rider ==
   0x14` takes the accuracy answer as its flag), and its table entry (`0x021ff450`, slot 20 →
   `func_ov024_021e4604`) draws `NextRandomMax(100)` against **12.5%** scaled by the target's
   added-effect resistance over 100 (`[status + 0x48]`, copied from `mon_btldata +0x4A` by
   `func_02089630` → `func_02082d38`; 0 on all 438 records), **12.5% flat on a metal body**, or
   **100% on a critical** (`0x021e4640`–`0x021e46e0`). A draw below the chance defeats the
   target through `ApplyDamage` (`ov_000::0215a004`, `0xffff`); a target holding `+0x14` bit 22
   is left at **1 HP** and the bit is cleared (`func_02088b34`, `0x021e4700`–`0x021e4760`).
   Four kind-1 records carry the rider: Pressure Pointer 71 (still refused on damage handler
   11), Assassin's Stab 78, Needle Shot 130 and 282. A non-metal target whose resistance byte
   is 0 spends no draw, so in practice only a metal body opens the roll. The kernel models the
   draw, both HP arms and the resistance; what sets the bit-22 guard is **[unknown]**, and the
   resolver does not write the cleared bit back (it reads its fighters, like tension).
   Every other rider stays refused.
   The same bit 10 also **auto-hits** (`RollAccuracy`, `ov_000::02156648`, `0x02156814`–`0x02156830`):
   after its die of 100 (`NextRandomMax(100)` at `0x021567d4`) and before the scaling accuracy
   (`0x02156868`) and the spoilt action's die of eight (`0x02156a90`), a party attacker whose
   weapon has bit 10 and whose action carries `+0x10` bit 18 returns 1 outright — the die of 100
   is spent, the die of eight is not, and no accuracy comparison happens. The port reads the two
   existing inputs, `Action::weapon_element` (bit 18) and `Fighter::poison_needle` (the weapon's
   bit 10), not a new duplication of the same bit. The instruction order in
   `accuracy.asm` is `ldr r0,[r7,#0x10]` / `tst r0,#0x40000` → `func_020851d8` → `movne r0,#1` →
   `bne 0x02156ae4` (the function's return), with the `0x10000` trait gate and the accuracy block
   after it. A dazzled needle user's spoilt (`+0x10` bit 3) action therefore never misses
   (`build/evidence/v4-needle-accuracy/`).
7. **What stays refused or absent.** The records of Metal Slash (64), Metalicker (126) and
   Quadraslash (517) carry damage handler 2 / handler 66: they are refused by **that** rule now
   (`Unsupported::DamageHandler`), not by number; Needle Shot (130) is modelled with its
   number-keyed `1.0` and its instant-death rider (point 6). The
   metal rules themselves are modelled, and the "+x against metal" and needle flags
   are the `Fighter` inputs `metal_bonus` and `poison_needle`, filled from the equipped weapon's
   record by `Character::fighter` (`party.rs`, `func_ov017_021b3780` + `func_02085128` /
   `func_020851d8`). Action `0xDB`'s zeroing is modelled now with the code's own
   `aim == 1 || number == 0xDB` gate (below, "Reach 8: one ally"). Action `0x61`'s second blow is modelled
   now (the next section). The combo gate has no second bit: neither the code nor the data reads bit 26
   (above, "The combo gate is bit 27 alone"). The weapon's
   element is modelled now (above, "The weapon's element"): on the ROM's metal bodies it is an
   exact `× 1.0`, so the 0-or-1 coin and the maximum's 0-or-6 stand; an element a metal body is
   immune to would skip the coin and leave 0.

Tests: `battle/tests.rs` (the miss, the 0/1 the coin leaves, the critical, the two exemptions,
Needle Shot's guard-0..3 rule (`needle_shot_deals_one_below_a_full_guard_and_the_coin_at_it`),
the instant-death rider (`the_instant_death_rider_draws_for_a_metal_body_or_a_resistance`:
no draw without metal or a resistance, the 12.5% on a metal body, the critical's 100%, the
1-HP guard arm), `quadraslash_is_spared_and_needle_shot_deals_one_and_metal_slash_deals_one_or_two`,
`1 + random(2)`, the aim gate, the two weapon flags, and
`the_poison_needle_auto_hits_after_the_die_of_one_hundred_before_the_die_of_eight` — a dazzled
needle bearer lands on every seed where a dazzled copper-sword hero misses on the die of eight,
with the generator walked by hand: five draws, the die of 100 present, the die of eight absent),
`tests/battle_rom.rs::the_metal_body_rules_read_the_rom_records` (monster 3 the metal slime and
monster 1 the slime, Frizz's miss, the three refusals by handler, Needle Shot's record and its
guard-0..3 amounts, the rider's 0 resistance on all 438 records and the metal-only kill, actions
71/78/282, action `0x150`'s miss) and
`tests/battle_rom.rs::the_equipped_weapon_sets_the_metal_and_needle_flags` (the seven bit-4 ids
and 19057 over the 1,423 records, the copper sword's two false flags, the metal weapon's and the
needle's, and the needle's exactly-1 blow through the party's adapter), and
`tests/battle_rom.rs::a_dazzled_needle_bearer_auto_hits_before_the_die_of_eight` (an action record
of the ROM bearing bits 3 and 18, item 19057 through the adapter: it lands on all 64 seeds while
the copper sword keeps the die of eight), and
`the_weapon_element_reads_the_rom_rows_and_the_metal_bodies` (above, "The weapon's element": the
fire and ice records, every metal body whole against 1–8, the metal slime's coin and tension, and
firespirit's half and 150%). The assembly of the two
functions and the constants they compare against are kept with the dumps
(`accuracy.asm`, `final-damage.asm`); the decompiler's `0x47 < number` reading of the
coin was refuted there by a separate challenger pass and by the disassembly. The item record
behind the two flags was attacked by a separate challenger pass too (verdict confirmed; the ROM
relocation of the slot table, the two category switches and the table's raw bytes,
`build/evidence/v4-metal-equipment/challenger.md`). The chapter 2 route
is unchanged: `verify.ps1 -Only long` re-ran the pilot to event 2750 with the pinned digest
`d721c11fd0d2…`, 964 checkpoints (`build/evidence/v4-metal-rules/route-2750.jsonl`), and
`chapter_two_coverage_lists_what_the_kernel_and_the_ai_resolve` now asserts that no chapter-2
monster is metal and that action `0x150` is not one of its ways.

### Propeller Blade's second blow (`ov_024::021eb5d0`, `ov_000::02156648`)

Action `0x61` (97, Propeller Blade; `actdt_b`, kind 1, reach 2, MP 2, `+0x10` bits 3/4/5/6/11/
13/24, `+0x1C` bits 14–18 **0**, a 1,999 cap) is the one action `ResolveAction` strikes **twice**
at a single target, and its second blow cannot miss, be dodged, be blocked or be a critical.

- **The target list.** Before the per-target loop the function builds the selection's list
  (`func_0x021540c8` / `func_0x0215440c` fill `local_1c4`), then at `0x021eb948`–`0x021eb968`
  reads the action number: on `0x61` it sets the count to **2** and copies `local_1c4[0]` into
  `local_1c4[1]` (`addeq r0,sp,#0xcc` / `ldrsheq r1,[r0,#0x48]` / `moveq r11,#0x2` /
  `strheq r1,[r0,#0x4a]`). `func_ov024_021e8dc0` (`0x021e8dc0`) then repeats every entry by the
  action's **hit code** — 1 for 0, 2 for 1, 4 for 6, 5 for 9, a die of 3–4 / 6–8 for 3 / 11 — so
  the ROM's code 0 leaves exactly `[t, t]`. Any other target the selection held is discarded;
  the action reaches one anyway (reach 2).
- **The forced pass.** The loop keeps a counter at `[ctx + 0x18]`, cleared at `0x021ebda0`
  before the loop and stepped after each pass (`0x021ed0f8`–`0x021ed104`). At
  `0x021ec438`–`0x021ec48c` it reads the
  action number again: when it is `0x61` and the counter is **above 0**, it sets the local passed
  as `RollAccuracy`'s seventh argument to 1 and clears the target's staging byte `+0x1C` bits
  `0x2` (dodge), `0x4` (block) and `0x80` (critical) — after that pass's evasion and block rolls
  have already set them.
- **No accuracy draw.** The seventh argument (`param_7`) is tested at `0x0215678c`–`0x02156798`
  (`ldrb r0,[sp,#0x38]` / `cmp r0,#0x0` / `movne r0,#0x1` / `bne` the return): nonzero returns
  **1** with no draw. The metal-body early miss (`0x0215679c`–`0x021567c4`) and the die of 100
  (`0x021567d4`) come *after* that branch, so the forced pass skips both, as it does the
  needle's auto-hit, the scaling accuracy and the dazzle's die of eight. The two status gates
  above the branch (`0x02156698`–`0x02156710`) still run; the port does not model them on either
  pass.
- **Everything else repeats.** The per-pass die of 100 (`0x021ebf28`, stored at
  `[battle + 0x8e6e]`), the critical roll (`0x021ec32c`), the evasion roll (`0x021ec388`) and
  the block roll when not dodged (`0x021ec3f8`) happen again; `GetAttackBaseDamage` and
  `CalculateFinalDamage` then run on a **clean, non-critical** blow, so the damage takes no
  dodge/block zero and no critical multiplier. The wake bit draws its roll again after each pass
  that deals at least 1, and the rank factor, tension, guard, coin, combo table and cap all apply
  per blow. The rider dispatch runs per pass too; this record's rider is 0.
- **The death check is per pass.** The head-of-pass guard — `func_0x021536e0` (no such
  combatant), `0x02010098` (the live record's gone bit) and `func_ov024_021e6798` (`+0x18` bit
  0x2000) at `0x021ebfec`–`0x021ec01c` — runs **after** that pass's die of 100. A target the
  first blow killed therefore costs the second pass one die of 100 and nothing else.
- **The port.** `battle/resolve.rs`'s `SECOND_BLOW` gives action `0x61` two passes over the same
  `Fighter`: the die, the critical, evasion and block rolls repeat, `landed` is forced with no
  draw, and the amount and HP of the two blows add up. `TargetOutcome`'s flags describe the
  last pass that ran (the forced one on a surviving target), the staging state the original
  leaves. Two limits: the kernel carries one outcome per target, so the DS's two damage popups
  are reported as one total; and the original drops any target past the first — unreachable,
  since the reach-2 selection yields one.

Tests: `battle/tests.rs::propeller_blade_takes_a_second_pass_with_no_second_accuracy_die` (128
seeds, both blows replayed by hand: the total, the HP, the staging bits and the generator state,
including seeds where the first blow was dodged or blocked),
`the_forced_second_blow_hits_a_metal_body_that_the_first_missed` (the metal gate is behind the
`param_7 == 0` branch, so the forced pass draws no accuracy die and deals full damage) and
`a_second_blow_at_a_target_the_first_blow_killed_costs_only_its_die`;
`tests/battle_rom.rs::propeller_blade_carries_the_second_blow_and_resolves_two_passes` (the
record's fields, hit code 0, two passes at a 5,000-HP slime with seven more draws each seed, and
a 1-HP target's one extra die). The 306 oracle vectors replay the plain Attack, Crack, Crackle,
Woosh and Heal, none of them action `0x61`, so they cannot move (`actions_match_battle_emulator`
still agrees on all of them).

### Action fields (EU action tables, read with `cargo dq9re gp2 data/prm/actdt_b.gp2`)

Decoded from the European `actdt_a_en.nat` / `actdt_b_en.nat` / `actdamage_*.nat` for actions
1, 2, 9, 12, 16, 18, 30, 31, 223, 224: the fields of `Action` in `battle/model.rs` carry the
wiki bit names, and these records bear them out (**fact**, EU):

| action | `+0x10` | reach | crit % | kind | scale | cost | range (spread / party min / monster) |
|---|---|---|---|---|---|---|---|
| 1 Attack (2 identical) | `0x01ff3bf8` | 5 | 100 | 1 | 2 | 0 | none |
| 223 / 224 (Attack variants) | `0x01ff3a78` | 4 / 3 | 100 | 1 | 2 | 0 | none |
| 12 Crack | `0x7451` | 2 | 50 | 1 | 2 | 3 | 5 / 30 / 17 |
| 16 Crackle | `0x7451` | 4 | 50 | 1 | 2 | 8 | 8 / 50 / 33 |
| 18 Woosh | `0x7411` | 4 | 50 | 1 | 2 | 3 | 8 / 16 / 14 |
| 30 Heal | `0x0100a401` | 2 | 50 | 2 | 2 | 2 | 5 / 35 / 35 |

So: Crack and Crackle are blockable (bit 6) and Woosh and Heal are not, the plain Attack is
dodgeable and blockable and carries bits 16, 17, 18 (the accuracy die, the falloff, the weapon
element), the combo bit (`+0x2C` bit 27) is on the Attack and Crack and **off on Crackle, Woosh
and Heal**, and every `+0x1C` bits 14–18 and every rider/handler of these is 0. These are the
flags BattleEmulator's spells draw with (a block draw for Crack and Crackle only).

## Differential oracle

Two oracles in one host program, `build/oracle-harness/harness.cpp` (not committed: `build/` is
local; its source, the oracle patch and the build command are in
`build/evidence/j4-battle-kernel/`, `oracle-build.txt`):

- **Primitives** — the decomp's `Random.cpp`, `CritRateCalculation.cpp`,
  `BasicAttackCalculation.cpp`, compiled **unchanged** on the host (`-ffp-contract=off`, SSE
  single operations = the ARM9's soft-float `_fadd`/`_fmul`), driven over: 24 seeds × 8 outputs,
  `NextRandomMax` at 2, 4, 8, 100, 10000 (64 draws × 10 seeds each), `NextRandomFloatBetween` on 8
  ranges (16 draws × 6 seeds, compared bit for bit), `CalculateCritRate` for **every deftness
  0..=999** × (skill 1.0, 0.5) plus accessory/book/hit combinations, `RoundUp`, and 160
  `CalculatePhysicalDamage` runs comparing the `f32` bits **and** the generator state (so the draw
  count). All match: **fact**.
- **Actions** — BattleEmulator's `callAttackFun` (MIT) with two edits (`oracle.patch`): the
  critical thresholds (compile-time constants) become runtime variables and a probe records the
  position after the action's own draws, crit, dodge, block and amount. 306 vectors: party plain
  Attack (40 normal, 40 critical, deftness spread across 0..999 with specials 149–160, 233, 999),
  monster plain Attack on the hero (evasion 2, block 0.5, combo counter 0..4; 40 normal, 18
  dodged, 10 blocked, 18 of 1 damage or less), Crack, Crackle, Woosh (wind resistance 75) and Heal
  (20 normal and 15 critical each). Compared: draws spent, critical, dodge, block, amount, MP.
  **All 306 agree**, with the one deviation below on 4 of the 15 Woosh criticals.

BattleEmulator calls the action with `(*position) += 2` before its own draws: two draws that the
kernel's contract starts **after** (the test advances the generator by two). What they are is not
established (**[unknown]**; the wiki lists four actions that draw before any target, which is
not this).

### The chapter 2 kinds and the oracle

BattleEmulator (commit `6c4ad874…`) does not model Defend, Buff, Accelerate, Dazzle, the
medicinal herb or a call for backup: `callAttackFun`'s switch has no `BUFF`, `MEDICINAL_HERBS`,
`ACCELERATE` or `DAZZLE` case (its `BUFF` and `MEDICINAL_HERBS` constants only name actions), its
`DEFENCE` is an enemy attack named so, and `KASAP`/`DECELERATLE` model the *down* kinds 4 and 5
with a seven-turn state the game writes as six. No new vector could therefore be produced from it
for this batch; the 306 existing vectors still replay unchanged, and the statuses and handlers are
pinned by the Ghidra reads (`build/evidence/j4-battle-actions/ghidra-{handlers,kinds,status}.txt`)
and the 20-seed whole-battle tests instead. The kernel batch's harness and its patch lived in
`build/` of that batch's worktree and were not kept: `docs/re/battle.md` records the method, not
the program.

### Oracle deviation: Woosh critical, who is right
BattleEmulator truncates the critical's damage to an integer, then applies Woosh's `× 0.75`, then
truncates again. The game's `CalculateFinalDamage` keeps the float through `× GetResistance` and
has a single float-to-int conversion at its end (EU decompilation, `_fmul` at line 182,
`_ffix` at line 594). The kernel follows the game: on 4 of 15 Woosh criticals it returns the
oracle's amount plus 1 (never otherwise); the test accepts exactly "+1" on a Woosh critical and
asserts the count is at most the number of Woosh criticals. Which is right in play is
**[hypothesis]** (the oracle may be right if Woosh's 0.75 is not the resistance but a separate
integer step in a damage handler; Woosh's EU record has handler 0, so the resistance reading is
the one the code supports; a state of the original at a Woosh critical would settle it).

## The battle's flow (batch `j4-battle-flow`)

Implementation: `battle/{setup, round, ai, end}.rs`. Tests: `battle/flow_tests.rs` (synthetic) and
`tests/battle_rom.rs` (whole battles on the ROM, seeded). Ghidra evidence under
`build/evidence/j4-battle-flow/` (local): `ghidra-process-turn.txt`, `ghidra-turn-helpers.txt`,
`ghidra-exec-helpers.txt`, `ghidra-ai-arm9.txt`, `ghidra-ai-targets.txt`, `ghidra-retarget.txt`,
`ghidra-party-target.txt`, `ghidra-flee.txt`, `ghidra-victory.txt`, `ghidra-resolve-action.txt`,
`ghidra-reset-status.txt`, `ghidra-prio.txt`. EU addresses; overlay ones are the USA's. The wiki pages
*Battle-Resolution*, *Battle-AI*, *Battle-Weight-Tables*, *Event-Battles* gave the structure (USA
readings); everything below marked **read** was checked in the European decompilation.

### Setup (`setup.rs`)

- **Fighter of a monster** from `mon_btldata`: HP drawn by `init_monster_hp` on the **world's**
  generator, one draw per monster in the order they stand (group by group: **[hypothesis]** for the
  order), table HP for a set battle (no draw); MP, attack, defence, agility; evasion and block
  grades through `GRADE_RATES`; resistances; metal from `mon_data` bit 12.
- **Action of the kernel** from the action tables, the range looked up in the action's own half
  (`Skill`): amount a blow (range 0, multiplier 1.0) or a range record, scaling `Some` when
  `+0x18` bits 16–17 are 2 and bit 14 or 15 names the number, `scales_accuracy` when they are 1.
  `tests/battle_rom.rs` checks that the adapter gives the numbers the oracle's hand-decoded actions
  carry (Attack, Crack, Heal).
- **Read in code** (facts): `+0x08` bits 8–9 are the **side an action aims at** (1 the opponents,
  2 its own; `func_ov000_02154a04` branches on it; the "metal" reading of the formats crate is the
  same field); `+0x0C` / `+0x0E` (u16) are the targeting handler of an AI mode 1 / mode 2 monster
  (`func_ov024_021f66cc`); `+0x1C` bits 14–18 are the **hit code** (`func_ov000_0215fbe0`);
  `+0x2C` bits 14–19 the **turn class** (`func_ov000_0215f1ac`).
- **Monster record `+0x10`** (read): bits 3–4 the **AI mode** (`func_ov000_02159d94`), 5–7 the way
  rule, 8–10 the **extra-actions class** (`func_ov000_0215f57c`), 13–15 evasion grade, 16–18 block
  grade, 20–25 the once-a-battle mask, bit 26 "remembers its attackers" (`func_ov000_02154f30`).
- `ResetBattleStatus` (`0x020891dc`, read) zeroes the way counts (`+0x38`) and the extra-actions flag
  (`+0x3c` bit 0): they start at 0.
- A set battle (`eventbattle.bin` record, `scenario::battle`) is `BattleSetup::set_battle`; an
  encounter is `BattleSetup::encounter` from `(monster, count)` groups (at most 3 groups; the
  groups are built by the encounter batch). `fld_mondata`'s "run margin" is **not** read by the
  battle's flight (below): it belongs to the field (**[hypothesis]**).

### One round (`round.rs`; `ProcessCombatTurn`, `ov_000::0215d63c`, read)

Draws on the battle generator unless said, in this order:

1. **Flight** at the command phase (below), world generator.
2. **Initiative**: the standing party in slot order, then the monsters group by group
   (`func_ov000_02153e40`); each scored `(float)agility × NextRandomFloatBetween(0.51f, 1.0f)` on the
   buffed agility held to 999 (`0.51f` = `0x3f028f5c` at `0x0215e40c`). In the **first round**
   (`[battle + 0xe20] == 0`): surprise 2 (monsters) skips every party member and, for each monster
   after the first scored, draws `NextRandomMax(100)` first and skips it above `0x42`; surprise 1
   (party) skips every monster; skipped combatants are not scored and draw nothing. Sorted highest
   first by `func_020749ac` (a non-stable quicksort): **[hypothesis]** that ties break by order.
3. **Commands**, in that order, all before any action: a monster chooses its way and targets
   (below), then `func_ov000_0215f57c` draws `NextRandomMax(2)` **always** and returns
   `[0, coin, 1, 2, b, …][class]` extra actions (table bytes `0, 0, 1, 2` at `0x02182a6c`; `b` is the
   flag the function sets on its first call), each extra one a new way choice. A monster of AI mode 2
   chooses at its turn instead, and spends MP: refused (`Unsupported::AiMode`), as is mode 3.
   A party member's command is the player's under Follow Orders (tactic 5: the demo's value for every
   member, and the hero's after every load); under any other tactic the engine chooses at the member's
   turn with the draws of `func_ov024_021f8f20` (below, "The companions' tactics", `Command::Tactic`).
4. **Turn classes** (`func_ov000_0215f1ac`, read; classes from `0x02182aac` = 10, 5, 1 and `0x02182a5c`
   = 32): a party action with `+0x10` bit 19 and a weapon with bit 6 first; then classes 10, 5, 1
   each stably moved to the front (so 1 leads), then class 32 stably to the back. Plain Attack and
   the spells are class 0.
5. **Execution**, record by record; a combatant fallen before its turn does not act:
   `NextRandomMax(100)` (`func_ov000_0215833c`: the actor's status roll, drawn whatever its
   state); the targets are settled (`func_ov000_0215440c` for a monster: the chosen ones still
   standing, a group or everyone reach rebuilt from the whole side, none left → a fresh default
   pick; `func_ov000_021540fc` for a party member: the chosen target, re-chosen by
   `func_ov000_02153aa4` with `NextRandomMax` when it has fallen); `func_ov000_0215fbe0`'s **two
   draws** and its hit table (`0x02182a85`: `0 0 0 [3..4] 2 4 0 7 3 0 1 [6..8]` by hit code;
   anything above 0 strikes several times at random targets: refused); then `resolve_action`;
   then `func_ov000_02157d3c`: the party down is a defeat (`[battle + 0x8e14] = 2`), the monsters
   down a victory (1), the defeat first; while the battle goes on, `func_ov000_0215858c` draws
   `NextRandomMax(100)` for the actor (its status tick; every other draw in it is gated by a status).
6. The round counter goes up. **[unknown]** whether the round's end draws (status ticks at the end
   of the round, `func_ov000_0215e6e8`): none is modelled.

Not followed, **[unknown]**: what `func_ov000_0215b278`, `0215ae80`, `0215b5a0`, `0215ab88`,
`0215b198`, `0215bbbc`, `0215bf5c`, `0215c2d0`, `0215c4cc` (called after each action) draw through
nested calls: the direct calls were searched and none draws; `func_ov000_0215704c` (the monster's
"charmed by its target" roll, status byte `+0x53`) draws only when that byte is not 0, assumed 0;
`func_ov000_0215fc60` (a battle kind, `[battle + 0x81fe]` = 800 or 801) is assumed 0.

### The gone target (`func_02010088`, `func_ov000_02153c0c`)

**The two bits.** A combatant is *gone* when either of

- `func_02010088` (ARM9 `0x02010088`, EU = USA, `arm9.c:10888`): `(record + 0x14 & 1) != 0`;
- `func_ov000_02153c0c` (EU/entry `ov_000::02153c0c`, `ov_000.c:285`): `(record + 0x18 & 0x2000) != 0`

holds, where `record` is the combatant's live battle record (`combatant + 0x138`). The writers
say which case each is: `func_02088f68` (`arm9.c:112633`) writes `+0x14 = 0` and `+0x18 = 0x2000`
for a **death** (HP set to 0 just before it: `ov_024.c:1738`, `5595`, `5887`) and for **flight**
(action `0xE1`, the kind-0 handler `ov_024::021da670`, `ov_024.c:1738`; "Flee `0xE1`" below);
`func_02088e80` (`arm9.c:112597`) writes `+0x14 = 1` and clears `+0x18` when a fallen monster is
**removed and paid for** (`ov_000.c:4930`, `func_ov000_02155184` next). No other writer sets either
bit and nothing clears them. So both mean "not in the fight any more" for the target lists of the
actions modelled here; the revival-like kinds `0x12` (18) and `0x21` (33) deliberately reach the
removed dead (below), which is why no filter here is universal. Other readers agree: the revive
list at `ov_024.c:15651` takes the `+0x18`-clear first and then, under a budget, the `+0x14`-set
dead; the party counter `func_02053dd0` (`arm9.c:68116`) stops counting a member whose bit is set;
the spawn routine at `ov_000.c:10130` distinguishes the two.

**Where the construction tests them.** `func_ov000_0215e9fc` (party side, by the presence table
`[battle + 0x8e18]`), `func_ov000_0215eb1c` (monster side, group by group) and
`func_ov000_02153e78` (a group of the opposite side, `param_4` the group's `+0x17c`) all append a
candidate only when `!gone`: the `+0x18` bit (0x2000) is tested on every candidate, and the
`+0x14` bit only when the caller asks for it (`param_4 & 1`), while `param_4 & 0x10` turns the
`+0x18` test off. `func_ov000_021540fc` (a party action's targets) passes **1** to the
opponent builders and to an own-side group/everyone, except on action kind `0x21` (33), where the
own-side list passes 0 (the dead included, for the revive-like kinds); a single chosen target is
re-drawn instead: `func_ov000_02153aa4` (a monster: only when the chosen target's own group has
none standing does `NextRandomMax` pick a group that has one, then `NextRandomMax` picks a
standing member), `func_ov000_02153c24` (the group alone), `func_ov000_02153cc0` (own side: a
gone target becomes the actor, no draw). Ids above `0xc0` name monsters, below 4 the party.
`func_ov000_0215440c` (a monster action's targets) does the opposite: the builders fill its local
list with `param_4 = 0` (dead included), then the copy loops keep only the candidates that are not
gone (`ov_000.c:883`–`899`; the `0x21` block's own at `848`–`880`) — action kinds `0x12` (18) and
`0x21` (33) excepted, which keep every listed target on purpose. Either way the list a modelled
action resolves holds standing targets only.

**The resolution re-check** (`func_ov024_021eb5d0`, `ResolveAction`; EU = USA). Its loop, per
settled target, in this order:

1. `NextRandomMax(100)`, stored at `[battle + 0x8e6e]` (`0x021ebf28`–`0x021ebf38`) — drawn for
   **every** target, gone or not;
2. `func_ov000_02154c68` (`0x021ebf4c`; EU `ov_000::02154c68`, `ov_000.c:1047`): a target that is
   gone is **replaced** for an action whose `+0x1C` bits 14–18 (the hit code) is one of 3, 4, 5,
   7, 8 or `0xb` — a fresh list is built with the action's aims/reach and `NextRandomMax` picks
   one; for every other hit code the id comes back unchanged (this is the several-blow family
   the port refuses, `Unsupported::HitCode`);
3. the guard at `0x021ebfec`–`0x021ec018` (`if (target != 0 && !func_02010088(target))`, plus the
   action numbers `0x12`/`0x21` that bypass it and resolve anyway): when the target is gone, the
   pass is skipped (`b 0x021ed0f8`, the loop's only increment) — no critical, evasion, block,
   accuracy, amount, damage, wake, kind or `func_0208978c` write, and no combo reset. This guard
   reads `+0x14` only; the `+0x18` bit is the construction's and the loop head's. The loop's
   head (`0x021ebe88`–`0x021ebea4`) also stops when the **actor** is gone (`func_02010088` and
   `func_ov024_021e6798`, the same `+0x18` bit).

**The port.** [`Battle::gone`] is the union of the two states the model can hold: HP 0 (the death
and removal paths both land there) and [`Battle::has_fled`]. [`Battle::alive`] is its negation, so
a fled monster is out of every list even if a caller restored its HP. Every construction site
(`party_standing`, `monsters_standing`, the re-picks) already reads it; the two kinds that keep
the dead on purpose (18 and 33) are not modelled. The resolver now mirrors
the per-target order: `resolve_action_with_attack` takes a `gone` mask, draws the die of 100
first and then skips the pass, so rank in the falloff and the generator stay the original's
(`a_gone_target_costs_its_die_of_one_hundred_and_nothing_else`). The mask is the construction's
union (`+0x14` or `+0x18`), a superset of the resolution guard's `+0x14` test; neither can be set
on a listed target of a modelled action. The skip is unreachable from
[`Battle::round`] for a modelled action: every list is re-settled from the standing at the moment
it resolves and no modelled hit code strikes more than once, which
`no_chapter_two_action_reaches_a_gone_target` asserts over the Hexagoon, the chapter 2 groups and
eight ways' monsters × 20 seeds (every outcome has `hp_before > 0`). The public
[`resolve_action`] keeps `None`, the all-standing contract the 306 oracle vectors enter through
(`a_standing_target_list_ignores_the_gone_mask`). Tests:
`a_monster_killed_earlier_in_the_round_is_not_struck_again`,
`a_monster_that_left_the_battle_is_never_targeted_again`.

### The acting-unit redirect (`ov_024::021e9f68`)

`func_ov024_021e9f68` (entry `0x021e9f68`, `0x568` bytes, `ov_024.c:12094`) runs per target in
that loop, after `func_ov024_021e9b74`, on a target that is not gone. Its head requires a live
resolution context (`[ctx + 0xc] != 0`), the target combatant to exist, not be gone
(`func_02010088` 0) and not be stopped (`func_ov024_021e6798` 0, the `+0x18` bit 0x2000), and
`func_ov024_021e7ba8(target) == 0` (the target's `+0x18` bit 0x800 clear). It takes the resolution
context, `*param_2` (the actor's id), `*param_3` (the target's id), the action record
(`param_4`) and a one-byte out flag (`param_5`), and **swaps the acting and target ids** when one
of five gates fires, so the caller resolves the action from the other unit:

- **Bounce.** Action `+0x10` bit 10 (0x400 — the spell flag; 69 records on the EU action table)
  **and** `+0x08` bits 8–9 at **1** (the action aims at the opponents — `Skill::aims`, not its
  reach), the actor and target differ, and the target's `+0x14` bit 9 (0x200). That bit is
  *Bounce* — `func_020888f4` sets it with a count of 5 (`arm9.c:112000`) and its expiry line is
  `actmsg` 451, "The shining wall of light in front of … disappears". The spell is reflected:
  `*param_2 = *param_3`, `*param_3` = the old actor, `[ctx + 0x76] = 0`, `*param_5 = 1`,
  return 0 — the same action resolves from the bounced unit, and the tension gate
  (`[ctx + 0x76]`) is cleared.
- **A party member's reflect trait.** The same gate, target a party slot 0–3, whose live record
  passes `func_02085474` (`arm9.c:108798`: a learned-skill/equipment bit 18 of the entry at
  `live + 0x2f4 + id × 0x2c`), and `NextRandomMax(4) == 0` — a 1-in-4 reflect, same swap and
  flag. **One draw** on the quarter, and only for a target that passes the trait test.
- **Counter Wait / Back Atcha / action 329.** Action `+0x10` bit 7 (0x80 — the physical blow
  family: 78 records, the plain Attack among them), **not** an action-1 blow whose acting party
  member's weapon reaches a group or everyone (`func_ov024_021ea500(action, *param_2) == 0`: the
  action's number 1 and the *actor's* `live + 0x2f4` bits 0–1), and
  `func_ov000_02155f9c(battle, target) == 0` (the target is present, not gone, and not in the
  two statuses that predicate reads: `func_020882f8`, `func_ov000_02156038`/`02156050`), and the
  target's record `+0x21` — the category of the action it
  queued this round (`func_ov000_021537b8` sets it from the table at `0x02182e24`: 11 triples
  `(action, category)`, e.g. 3 Defend → 1, 96 Counter Wait → 4, 138 Back Atcha → 5, 146
  Whipping Boy → 6, 185 Selflessness → 7, 182 Forbearance → 8, 329 → 9) — is **4**, **5** or
  **9**:
  - 4 (Counter Wait): the first time, `func_0x02156558` decides (0: state byte 2, no swap;
    otherwise swap) and the per-target state byte at `ctx + 0x38/0x3c` records it; state 1 swaps
    without a test. Return **1**, and the caller replaces the action with **action 1** (the plain
    Attack): the counter-attacker strikes back.
  - 5 (Back Atcha): a fresh target is built for the target's side
    (`func_0x0215e9fc`/`0215eb1c`, drawn with `NextRandomMax` unless the target's own record at
    `ctx + 0x20/0x28` already holds one), then the swap; `[ctx + 0x77] = 1`; return 0 (the same
    action, redirected).
  - 9 (action 329, name empty in `actname`): `NextRandomMax(5)` and the eight-entry table at
    `0x021ea4cc`/`0x021ea4c8`; below 2 the list builder takes the target's own side
    (`0215e9fc` party slots or `0215eb1c` monsters), otherwise the other side, and a fresh
    target is drawn with `NextRandomMax` unless the target's own record at `ctx + 0x20/0x28`
    already holds one; `*param_2 = *param_3` when it differs, `[ctx + 0x77] = 1`, return 0.
    When the drawn target is the target itself (`021e9cb4`, event 10) the ids stay and return 0
    leaves the tension gate untouched.
- **Reverse Cycle.** Action `+0x10` bit 2 (0x4), `+0x08` bits 8–9 at 1 (aimed at the opponents),
  the target's `+0x14` bit 26 (0x4000000). That bit is *Reverse Cycle* (`func_02088944`,
  `arm9.c:112033`; expiry line `actmsg` 452): the ids swap and `[ctx + 0x76] = 0`, return 0.

Return 1 tells the caller to use action 1 for the redirected actor; return 0 keeps the action
record. The caller then re-checks the (possibly redirected) target at `ov_024.c:13663` — action
kinds `0x12`/`0x21`, or a target that exists and is not gone — and only then resolves the pass
and writes the `func_0208978c` memory.

**Reachability verdict for the port's model.** The redirect is reachable and is modelled on the
reachable arms (`crates/dq9-core/src/battle/round.rs`, `resolve_redirected`). The code/data
path: `func_ov000_021537b8`'s category table (`0x02182e24`) writes `+0x21` at command entry for
actions 96 (4), 138 (5) and 329 (9); the party's `itembtlprm` `+0x00` bit 18 on worn armours
13020, 13172, 13173 and 13506 becomes `Fighter::reflect_trait` (`func_02085474`), and skill
panel 54 (`func_02083b00(live, 0x36)`) with the vocation sets `Fighter::counter_panel` and the
table byte at `0x02182ab8`. Those inputs are part of `Battle`'s model (synthetic tests
`queued_counter_wait_and_back_atcha_redirect_the_monsters_blow`,
`action_329_redirects_the_attack_to_the_drawn_side`,
`the_reflect_trait_swaps_a_spell_from_a_party_target`,
`the_counter_panel_rolls_the_vocation_table_and_redirects`, and the party test
`a_party_fighter_carries_the_reflect_trait_and_counter_panel`). The queued category is written
for party `Act`/`Item` skills and for monster ways by `set_command_category`/
`set_monster_category`; a monster record whose way is 96, 138 or 329 therefore also arms it.
Action 1 is loaded into `BattleSetup::skills` for the return-1 Counter Wait / passive-counter
blows. Evidence: `build/evidence/battle-acting-redirect/verify.txt` (`41e10caeff80`),
`parity.txt` (`2e363a5fc976`), `check-docs.txt` (`550a5118e467`).

**Explicit bounds.** Every unmodelled arming or detail refuses/keeps the plain path instead of
guessing:

- Bounce (kind 31) and Reverse Cycle (kind 32) - actions 55, 137, 104 and 392 - are not in
  `MODELLED_KINDS`: `validate` refuses them, so the `+0x14` bit 9 / bit 26 gates cannot fire in
  the port. The unconditional Bounce reflect status gate is likewise unreachable.
- The target status `+0x18` bit 0x800 (`func_ov024_021e7ba8`), bit 0x2000 (`func_ov024_021e6798`)
  and bit 0x400 (`func_02156404`) has no setter in the port; the 50..74 stored-die branch of
  `func_ov000_02156558` is therefore unreachable and not modelled. The reachable passive-counter
  branch is `func_02083b00(live, 0x36)` + `NextRandomMax(table[vocation]) == 1`.
- Categories 6 to 8 (Whipping Boy, Selflessness, Forbearance) are outside the redirect's 4/5/9
  switch and keep the plain pass. Action 0x61 keeps the plain resolver (its two passes are
  modelled outside the redirect). Actions 0x70/0x48 only draw the extra die of two in the
  redirected critical branch; their random-target rerolls remain refused.
- `func_ov000_02155f9c`'s target gate uses the port's `cannot_act` (paralysis, sleep, lost
  turn) and `alive`; `func_0x02154c68` between the target-pass die and the redirect call is not
  modelled. The redirect path settles one target at a time; chaining actions against several
  targets still refuse with `Unsupported::ComboMultiTarget`. `Event::Acted` keeps the original
  actor and skill number, while its outcome target is the unit actually resolved.
- **[unknown]**: action 329's name (the `actname` string is empty); the category table covers
  11 actions only.

### Monster AI (`ai.rs`)

- **Way rule** by `+0x10` bits 5–7 (`func_0208a91c`, table at `0x020f10b0`): 0, 1, 2, 4 the weight tables
  (`0x020e8cba`, `NextRandomMax(256) + 1` walked down six weights, the way tried, then down to the
  first, then up: `func_0208a370`); 3 in turn (count, `(count + 1) mod 6`, six tries); 5 a pair
  with a draw's low bit (`NextRandom`, three tries); 6 the first way then a draw among the rest
  (`NextRandomMax(5)`, even `NextRandomMax(1)` draws); 7 (group count) refused. None usable →
  action 2 (the second plain Attack) through the default pick. All read.
- **Usable** (`func_0208a03c`, read, AI modes 0 and 1): action `0xE1` is not usable in the
  monsters' surprise round; a way in the once-a-battle mask is not usable when its **group** has used
  it; otherwise the way's targeting handler decides, and a usable way marks itself used for the
  group (any way, kind `0x22` excepted). The MP test applies in mode 2 only (`+0x3c` bit 3 is
  cleared by the reset).
- **Targeting handler** (`func_ov024_021f66cc`): the table is indexed by `+0x0C` in mode 1 and
  `+0x0E` in mode 2, and by 0 in mode 0 (and above `0xa0`). Modelled: **0**, the default pick
  (`func_ov000_02154a04`: reach 1 the actor; aimed at the opponents reach 2 and 5 one of the standing
  party by the weighted pick, 3 and 4 all of them; aimed at its own side reach 2 a standing monster
  by `NextRandomMax`, **reach 8 one standing monster other than the caster** (`NextRandomMax` over
  the rest, the caster alone with no draw; below, "Reach 8: one ally"), 4 its group, 3 all; then
  `func_ov000_0215fbe0`), and **112**, Flee (usable only
  when the mean attack + defence of the whole party, the fallen included, summed in a `short`, is at
  least three times the monster's own: `func_ov024_021f418c`). Any other handler is
  `Unsupported::TargetHandler`.
- **Weighted pick** (`func_ov000_02154f30`, read; `build/evidence/j4-grudge-enrage/ghidra-weighted-pick.txt`,
  `398f84e9a78c`): weight 2 per front-line standing member, 1 per
  back-line one; `NextRandomMax(total) + 1` walked down; a second draw `NextRandomMax(count)` only
  if the walk ends unspent. A monster whose record `+0x10` bit 26 is set adds **+2** for the party
  slot held at the record's `+0x32` and **+1** for the one at `+0x34`; a member held in both slots
  takes both. The memory is written by `func_0208978c` (EU `0x0208979c`, read: `+0x32` into
  `+0x34`, the new slot into `+0x32`; `ghidra-remember-attacker.txt`, `9bbfed1ba6e5`), called once
  per target from the resolution pass of
  `func_ov024_021eb5d0` (call at EU `0x021ed0d4`; `ghidra-remember-xrefs.txt`, `496bb2a7aefb`) for
  every party member's action that
  resolves on a monster — a miss included, the write sitting outside the handler's success test.
  `Battle::last_attackers` and `Battle::target_weights` model it; the memory starts at
  **`0xFFFF`** — no attacker — because `ResetBattleStatus` sets the four halfwords at `+0x28`,
  `+0x2A`, `+0x2C` and `+0x2E` and the two at `+0x32`/`+0x34` to `0xFFFF`
  (`build/evidence/j4-grudge-enrage/ghidra-reset-status.txt`, `43fc396acbc6`), which no party slot
  can equal. Two further rules
  of the same reader are read but **not modelled**: a candidate whose record `+0x14` bit 27 is set
  halves its weight (`func_ov000_0215516c`; the page reads that bit as invisibility, B25, and the
  model has no invisibility status, so the bit is never set), and a monster
  whose record `+0x18` bit 12 is set returns the slot at `+0x2e` outright (`func_ov000_02155154`:
  the enrage/Knight Watch lock, below). Neither bit is set anywhere in this model, so no divergence
  is hidden — a small party already picks by the weights above. The pilot's route to event 2750
  (seed 7, a solo hero) is **byte-identical** before and after the model: 972 checkpoints and the
  whole journal (`build/evidence/j4-grudge-enrage/before-2750-checkpoints.jsonl` and
  `after-2750-checkpoints.jsonl`, `8ce4af30e497`; `before-2750.out` and `after-2750.out`,
  `b97be937ab35`; the baseline binary was built from `b11a38f` in a throwaway checkout).

### The companions' tactics (`ov_024::021f8f20`; batch `j5-tactics`)

**The value.** A member's tactic is `+0x13F >> 3` in the save record and `+0x94C` in the live member
object (`func_02082d6c` loads `byte >> 3`, `func_020830cc` stores `(+0x94C & 0x1F) << 3` and keeps the
face bits in the low three; `func_02086404` initialises a record to `0x28`, i.e. 5; `func_020a95a4`
sets `+0x94C` to 5 for the member that gets id 0 after every load — the hero). The tactics list
(`str_tm`, title 4250 "Set Tactics", 4251 a separator, **4252–4257**) has **six** labels, in the order
of the value:

| value | label (`str_tm`) | table | heals an ally below |
|---|---|---|---|
| 0 | Show No Mercy (4252) | A, `0x021ff084` | 0.08 (`0x3da3d70a`, pool `0x021f81d8`) |
| 1 | Fight Wisely (4253) | B, `0x021ff0d8` | 0.4 (`0x021f82fc`) |
| 2 | Mix It Up (4254) | C, `0x021ff12c` | 0.25 (literal `0x3e800000`) |
| 3 | Focus On Healing (4255) | D, `0x021ff180` | 0.6 (`0x021f84ec`) |
| 4 | Don't Use MP (4256) | B | 0.4 (`0x021f83f4`) |
| 5 | Follow Orders (4257) | none | — (the player's command; 5 is the demo's value for every member) |

The batch's brief says seven; the code has **six** values plus a **fallback**: `func_ov024_021f8f20`
returns at once for 5, takes 0–4 through `func_ov024_021f7478` and the handler of the table at
`0x021ff054` (six `(function, adjust)` pairs: `021f8144`, `021f81dc`, `021f84f0`, `021f83f8`,
`021f8300`, and null for 5), and sends any value of 6 or more to `func_ov024_021f8628` without
rolling anything — the plain Attack on the standing monster with the lowest HP share (below `1.1`,
`uRam021f8758`; the first of the lowest wins). The list never writes such a value. `func_ov024_021f7478`
selects the table by the tactic (`[ai + 6]`: 1 and 4 → B, 2 → C, 3 → D, else A). The decompiled
functions are kept in `build/evidence/j5-tactics/decomp_*.c` (local, with the manifest).

**The wants.** Each table is 21 rows of `[chance, minimum length × 10, weight low, weight high]`
(84 bytes; the four tables are contiguous at `0x021ff084`, read from overlay 24 at run time, never
copied into the repository). The encyclopedia's table of wants (DQ9 Encyclopedia, *Companion
tactics*) matches the ROM row for row on the rows compared (want 1 of A–D: never, `[35,5,50,99]`, `[90,5,100,199]`, `[70,5,50,99]`; want 4 of A `[100,10,60,80]`; want 0 `[100,0,100,100]` in all).
`func_ov024_021f7478` rolls them **only when `[ai + 7] == 0`**, which `func_ov024_021f73b8` clears and
`func_ov024_021f9030` sets before it calls: so the command-phase pass draws nothing, and the pass at
the member's turn (`func_ov000_0215767c`, before the status roll `func_ov000_0215833c`) draws, in this
order on the battle's generator: `NextRandomFloat01` (value dropped), 21 × `NextRandomMax(100)` (a
want is set when below its chance), 21 × `NextRandomBetween(low, high)` (the weight, a byte kept at
`[ai + 0x54 + k]`), one `NextRandomFloatBetween(0, 0.9)` (kept at `[ai + 0x30]`) — **44 draws**, none
after them in the handlers. A want is cleared when the battle length (`[ai + 0x0c]`) is below
`minimum × (standing party members) / 10`.

**The handlers** try slots of candidates in this order, the first whose best score is above zero
winning (`func_ov024_021f691c`), and fall back to `func_ov024_021f8628`; `n` is `[ai + 0x0c]`, the
estimated number of attacks the party needs for every monster (an integer):

| tactic | slots, in order |
|---|---|
| 0 Show No Mercy | `+0x4c8` heal, `+0x408` damage |
| 1 Fight Wisely | `+0x4c8` heal, `+0x498` revive, [`n > 3`: `+0x528`], then `n < 4` → `+0x438` attack, else `+0x3a8` best, `+0x408` damage |
| 2 Mix It Up | heal, revive, [`n > 3`: `+0x528`], then `n < 2` → `+0x3d8` buffs/protections, `+0x438`, else `+0x3a8`, `+0x408` |
| 3 Focus On Healing | heal, revive, [`n > 1`: `+0x528`, `+0x3d8`], `+0x438` |
| 4 Don't Use MP | heal, revive, [`n > 3`: `+0x528`], `+0x3a8`, `+0x438` |

The slots are filled by `func_ov024_021f9660`, which sends each learned action to the handler of its
kind (79 pairs at `0x021ffeac`, kind = action `+0x18` bits 5–11; kind 1 is `func_ov024_021fb490`),
each scoring per target with `func_ov024_021fa7ec` (a damage estimate: tension, element, family,
metal, status) and filling the slots in `func_ov024_021f9874` (`+0x4c8` the heal slot, weighted ×2 on
the lowest-share ally; `+0x498` revive; `+0x408`/`+0x438` damage, the latter only for
an action costing no MP; the others buffs, ailments, death). The encyclopedia's table of what each
tactic does with the slots agrees with these orders. Before the wants, `func_ov024_021f9030` (command
phase, tactic 0–4, action 1) tries four special moves — Knight Watch (`0x201`), Mercurial Thrust
(`0x45`), Defend (3, or `0x87` Defending Champion) and the protectors (`0x92`, `0xb6`, `0xb9`) —
without a draw.

**What the port models** (`battle/ai.rs`, `Command::Tactic`; draws and decisions at the member's turn,
before the status roll). Faithful, read: the value and its labels, the want tables, the 44 draws and
their order, the want gate by battle length, the handler orders for the slots below, the heal
thresholds, the ≥ 6 fallback, the first-of-the-lowest tie rule of `func_ov024_021f8628`. **Modelled
as a hypothesis** (the original's scoring was not followed to the end): the battle length is the sum
over standing monsters of the blows the party's strongest attack needs (`(A − D/2)/2`, held at one),
not the original's float estimator; a damage action's score is 60 % of the least and 40 % of the most
it deals (the least alone for Show No Mercy) as the encyclopedia states, with the blow's `(A − D/2)/2`
± a sixteenth and one, or the range record along the user's number, times the target's resistance
(no tension, family, metal, status); the heal chosen is the single-target heal the member can pay for
that restores the most of what the lowest-share ally is missing (cheaper on a tie); the damage target
is a monster the least estimate finishes, else the highest score, the more wounded winning a tie.
**Not modelled** (the candidates are absent, never approximated): revive (`+0x498`), buffs,
protections, ailments, instant death and the Fources (wants 1–7, 10–16 and 18 gate only those), group
heals and spells costing all MP, the special moves of `func_ov024_021f9030`, the `+0x528` slot, the
items (companions never use any), and the hero's own tactic (always 5). A kit holds the Attack and
every spell and ability `validate` accepts; a member whose tactic is not 5 and whose fight was given
no want tables stays the player's.

### Enrage (`ov_024::021eb08c`, read; not modelled)

**The record's fields.** `mon_btldata` `+0x24` is a word of **two trigger pairs**: kind A in bits
0–6 with its chance in 100 in bits 7–13, kind B in bits 14–20 with its chance in bits 21–27; bit
28 (byte `+0x27` bit 4) is a boss flag no instruction reads. `+0x28` and `+0x29` are the least and
most passes the state holds, drawn by `NextRandomBetween`. Both facts are read in
`ov_024::021eb08c` (`build/evidence/j4-grudge-enrage/ghidra-enrage.txt`, `f0b3cf311ca8`) and its
callees (`0x02088de8`, `0x02088e14`, `0x02088e58`): the function gets the target combatant, requires a
party slot as the provoking member (0–3), draws `NextRandomMax(100)` **before** any test, then
takes the pair whose kind equals the code asked; a draw below the chance fires. Firing draws the
length, stores it at the record's `+0x7e`, sets the record's `+0x18` bit 12, marks the combatant
(`+0x17f`), and writes the provoking slot at the record's **`+0x2e`** — the lock
`func_ov000_02155154` reads, which makes the weighted pick return that slot outright.

**The codes asked** (read at the call sites): `3` a party blow that took the monster's HP from at
least a half to below it, `4` the same across a quarter (`func_ov024_021da9e0`;
`ghidra-damage-ov24.txt`, `f0e8eb53e2e1`); `0x11` Whistle
(`func_ov024_021e0b48`), `0x12` Eyes on Me (`func_ov024_021e04e0`); `0x13` a party heal and `0x14`
a Zing (`func_ov024_021eb5d0`, the action's `+0x1C` bits 19–31 at 5 and `0xc`; which is which is
the wiki's reading, **[hypothesis]**); `0x18` a flag of the action record (`+0x0A` bit 0,
**[unknown]** what sets it). Every call iterates the **opposing side** (`func_0x0215eb1c`), so a
heal draws once per standing monster before each one's trigger is tested.

**Scope on the ROM** (`tests/battle_rom.rs`,
`the_grudge_bit_and_the_enrage_triggers_count_on_the_rom`; run
`build/evidence/j4-grudge-enrage/rom-counts.txt`, `4d05d28eb3e4`): 341 of the 438 records carry at
least one pair with a kind
and a non-zero chance (the page's 287 is not reproduced by the record's own word); the kinds
present are 3, 4, 0x11, 0x12, 0x13, 0x14 and 0x18. **The Hexagoon (set battle 2, monster 300) is
not one of them**: its word is `0x1000_0000`, both kinds and both chances zero, so no chapter-2
fight enrages and the target override is not modelled (the lock and `+0x18` bit 12 stay unread in
the engine). A heal or a Zing in a fight against an armed monster would make the original draw
`NextRandomMax(100)` per monster where the kernel draws nothing; none is modelled — the note's
open point on the draws after the wake roll stands.

### Flight (`Battle::try_flee`; `func_ov000_0215f7a8`, read; the command overlay is
`ov_026::021dd3dc`)

In order: the setup is a set battle → refused for good (`BattleError::FleeForbidden`, before any draw);
a monster of species 38, 39 or 40 in the battle → refused with no draw (`func_ov000_0215ed34`
lists the battle's groups, up to three, reading the species word at `+0x81b4` stride `0x18` from
the group count in bits 6–7 of `[battle + 0x81b1]`; the routine returns "no" on `species − 0x26 < 3`
before the surprise round is even considered — the page names them cannibox, mimic and Pandora's
box (**[hypothesis]** for the mapping), and the same range never surprises in `encounter.rs`;
disassembly in `build/evidence/j4-audit-fixes/rom-flight-species.txt`, `0f7ad1d25b5b`); the first
round with surprise 1 → away, no draw; no monster standing → away; the party's mean attack +
defence at least three times the monsters' mean (integer means over the standing) → away, no draw;
otherwise `max over the fleeing members of (int)(deftness × 0.05f) + 10`, held up to
`[25, 50, 75, 100, 65535][attempt]` (`0x02182c04`; the attempt counter `[battle + 0x8e1c]` goes up
on every such call), and `NextRandomMax(100) < percentage` on the **world's** generator.
Success ends the battle (`Fled`, no round). **[hypothesis]**: a failed flight costs the fleeing
members their turn and the round goes on (the flight state `ov_026::021d8ba0` state 0xb shows the
failure; what follows was not read). Test: `flight_is_refused_against_species_38_to_40`.

### End (`end.rs`)

Experience and gold accrue per monster beaten (`func_ov000_02155184`), once each; the victory
routine turns the sums into the totals `(uint)((float)sum × [battle + 0x8e3c])` (gold `0x8e40`):
both multipliers taken as 1.0 (**[hypothesis]**). Drops (`func_ov023_021f454c`): once per **kind**
(monster number in a group) in the order first beaten, rare then ordinary only if the rare did not
land, `func_02032380(oneIn) == 0` = `(int)(oneIn × ((rand() − 1) / 32767.0)) == 0` in `double`
(`0x020323d0` holds the divisor's high word), `oneIn` = 1, 8, 16, 32, 64, 128, 256, 0 (`0x021fd888`; 0
draws nothing), at most eight kept; the C library's `rand` is the caller's `CRand` (nothing in the
battle seeds it). Not modelled: the grotto and treasure-map branch, the group flags that force a
drop. Sharing the experience is `func_ov023_021f4098` (`Party::award_with`'s), weighed by the
member's level and by the battle's counter.

**The order the reward anchors impose** (batch `v3-reward-hooks`, EU code and the DQ9Recompiled
manifests' anchors, `docs/re/dq9recompiled.md` § 11):

| step | original (EU) | ours |
|---|---|---|
| totals | `ov_023::021edf54`: `(u32)(float([+0x8e28]) × [+0x8e3c])` → `ctrl+0x58c0`, gold `[+0x8e2c] × [+0x8e40]` → `ctrl+0x58c4` | `Battle::finish`: `(sum as f32) as u32`, both multipliers 1.0 |
| experience per slot | the same routine, per slot of the battle's mask: `func_ov023_021f4098(ctrl, slot, 0)` → `ctrl+0x5758 + 4·slot` (22360), **before** the results snapshot; every machine reaches `0x021ee4f4` once the array holds the leader's figures (guests receive them with message 106) | `Party::award_with` splits the total with `func_ov023_021f4098`'s formula and the battle's counter when the fight closes, before the level-up rows are read — the same numbers in the same order relative to the snapshot, for one player (`func_ov023_021f4098` scales the total by `1 + (connected players − 1) ÷ uRam021f442c` in a session; `award_with` has no such factor, the multiplayer path being unmodelled) |
| experience applied | `ov_023::021f5150`: each slot's `ctrl+0x5758 + 4·slot` added to `member + 0x138 + 4·vocation` | `Party::award_with`: the current vocation's experience |
| gold share | `ov_023::021f44d0`: `x = (float)ctrl+0x58c4 × ((float)u16 ctrl+0x58ce ÷ (float)u16 ctrl+0x58cc)`, raised to `1.0` when `0 < x < 1` (`0x021f4520`–`0x021f453c`, `0x200c088` = `fcmplt`; 0 stays 0), then truncated | the whole total: the ratio is 1 whenever the player stood through the battle (below), and the total is far above 1 |
| gold applied | `ov_023::021f5150`: the share is stored at `0x021f51ec` (`str r0,[r7]`, `r7` = the caller's `ctrl+0x5768`, the results amount) and added to the party's gold at `0x021f51f0`–`0x021f5208`, held to the literal `0x0098967F` | `Party::award_with`: `saturating_add`, held to `GOLD_MAX` |

`ctrl+0x58cc` is written from `ctrl+0x8e20` (the turn count, incremented by `func_ov000_0215e6e8`
at the end of every turn, `ov_000::02169770`'s call), and `ctrl+0x58ce` is counted once per turn in
`ov_026::021d8ba0` (the command-entry block that also adds the battle counter) for a player with at
least one member `func_02010088` answers 0 for. The ratio `0x58ce ÷ 0x58cc` is therefore 1 for a
single player whose party stood, and the whole total is stored and added — the `bat6.ml1` oracle
(13 gold from battle 26's 13) agrees with ours. A positive share below 1.0 is raised to 1.0 before
the truncation, so a player who was wiped for part of the battle still receives at least 1 gold; a
zero share stays 0. The two fields' multiplayer meaning remains **[hypothesis]** (which member
answers `func_02010088` and when); no reference observes it.

**The item-finding passes** (`func_ov023_021f454c`, read in the disassembly at `0x021f4618`–
`0x021f4b64`): the leader's pass (`psVar17[5] = 0xFF`) is followed by one extra pass per **party
slot** (`0x021f4628`: `slot = pass − 1`) whose member

- exists and is in the battle's mask (`0x0200ff2c`, `0x020a35f0`),
- is not held by `func_02010088` (`0x021f4664`): bit 0 of the live record's `+0xA8`, the same
  bit that freezes the battle counter (`PartyMember_AddBattleCounter`, `0x02053de0`, increments
  only when it is clear). Its meaning is **[unknown]** (`docs/re/party.md`). This port evaluates
  neither that bit nor an HP test: a member that took the bit mid-battle but kept a half counter
  would take an extra pass here where the original skips it — the one known divergence, dormant
  while nothing sets `PartyMember::item_finder`,
- holds at least **half** the battle's counter (`func_02053e0c ÷ ctrl+0x58cc ≥ 0.5`,
  `0x021f4674`–`0x021f4690`, a float compare),
- and carries bit `0xA4` of the live record's flag block (`func_02083b00(live, 0xA4)`, EU
  `0x02083b10`: byte `live+0x900` bit 4, `0x021f4694`).

That member's level (`func_0202053c`, EU `0x0202054c`, `0x021f46ac`) scales the pass: the rare
and ordinary `1/N` becomes `1/(N × 100 ÷ level)` (`0x021f49c4`–`0x021f49d0`,
`0x021f4a8c`–`0x021f4a98`), so its odds are `level ÷ 100` of the leader's. A step byte of 0
("one in one") is forced to 0 on an extra pass (`moveq` after the division, `0x021f49e0` and
`0x021f4aa8`), so a guaranteed drop is **never granted twice**; a "never" step stays 0 too.
**A second member's flag does add a pass**: the batch's premise that only the leader's matters is
refuted by this code. The pass order is the leader over every kind first, then each eligible slot
over every kind again, rare before ordinary inside each, so a kind can drop twice when its step
is not a guaranteed one. Our `Battle::finish` walks `0..=PARTY_MAX` that way and takes the slot's
level from `PartyMember::item_finder`; nothing in `dq9-app` sets that field yet (what grants the
flag is **[unknown]**). Tests: `an_extra_pass_never_replays_a_certain_drop`,
`an_extra_pass_needs_half_the_counter_and_rolls_n_times_one_hundred_over_the_level`.

**The battle's counter** (`PartyMember_AddBattleCounter`, `0x02053de0`; its only call site is
`ov_026::021dacb0`): one increment per command pass, for every slot of the battle's mask whose
actor exists — dead or standing, the call site tests no HP — unless bit 0 of the member's
`live + 0xA8` holds it. [`Battle::passes`] keeps it the same way (one increment per round for
every slot the battle holds), so a party present from the start has equal counts and the counter
cancels in the share; it separates only a late joiner and a held member (0 experience). The
facts, the disassembly and the open **[unknown]** (what bit 0 is) are in `docs/re/party.md`
§ "Sharing the experience". The same counter gates the item-finding pass above.

**The per-hit damage handoff** (`ov_024::021ec7ac`): the action executor stores the value
`ov_024::021e6a90` returned at `sp+0x54`, the amount the action-type handler applies and shows,
with `sp+0xD2`/`sp+0xD0` the attacker's and target's actor ids. Ours is the same quantity: after
tension, resistance, block/dodge, the coin, the combo table and the cap, `resolve_action` truncates
once into `TargetOutcome::amount` (`0x021e6a90`'s `_ffix`), subtracts exactly it from the target's
HP (`hp_after`), and the round reports that `TargetOutcome` to the caller (`Event::Acted`), so the
reward and the UI read one number. Test:
`the_final_damage_of_one_hit_is_the_hp_the_target_loses_and_the_report_carries`.

**The application's award** (`crates/dq9-app/src/battle/fight.rs`, `closing`): `Fight` passes
`Party::award_with` the battle's counter and `itembtlprm.nat`, so the ×1.05 shoes bonus
(`func_0208539c`) reaches the game; a single member still takes the whole total.

### The party's live status word at the fight's exit (batch `battle-status-writeback`)

The field's down flag is bit 0 of the member's **live** status word (`+0x130` word 0,
`0x020391ac`; `docs/re/movement.md`, "The party's companions"), not `hp == 0`. The battle writes
it twice in the original:

- **Per hit** (`func_020482e0`, `0x020482e0`, `arm9.c:58676`): a lethal blow sets the HP to 0
  and the word to `1 | (word & 4)` (bit 0 set, every other bit but the kept bit 2 cleared); a
  non-lethal zero leaves the HP at 1 and the word alone (`param_3` 0). `party::Status::damage`
  models it, but the kernel keeps its own fighters, so a KO reaches the party only at the exit.
- **At the exit** (`func_02048b0c`, EU `0x02048b1c`, `arm9.c:59211`): the battle's own exit
  `func_ov000_021688dc` calls it for every party member (`ov_000.c:15082`). It writes the live
  HP and MP (`+4`, `+6`) from the battle record's (`+0`, `+2`), then rebuilds the live word
  from record `+0x14`: word 0 set to 0, bit 1 → `| 2`, bit 0 → `= 1`, bit 2 → `| 4`. Bit 0 of
  the record is the battle's death flag: the damage applicator `func_ov000_0215a004`
  (`ov_000.c:4903`) subtracts the HP and, when it reaches 0, resets the record through
  `func_02088e80` (`0x02088e80`), which sets `+0x14 = 1` (keeping bit 2) and clears `+0x18`.
  So a member the fight fells leaves the battle down.

The port holds no battle record beside the fighter: `Character::settle_battle`
(`crates/dq9-core/src/party.rs`) takes the record's death flag as the HP 0 the app's HP
write-back left (`Fight::write_back`, `crates/dq9-app/src/battle/fight.rs`), keeps bits 1 and 2
(poison and the kept curse; the kernel's `Status::poison` is not yet written back into the party
record) and sets or clears bit 0.
`App::settle_battle` calls it on every member once the outcome's party is in, before the
wipe-out; `app/map.rs` then feeds the bits to `PartyField::step` (`0x020391ac`).
The wipe-out (`func_02010604`, EU `0x02010614`, `arm9.c:11320`) revives every member whose bit 0
is set through `func_02048150(member, 0, 1)` — HP filled and every bit but the kept one
cleared — and `func_020482bc` (`0x020482bc`, MP to the maximum); the church's Resurrection
calls the same `func_02048150` (`facility/church.rs`). **[hypothesis]** record bits 1 and 2 are
the live word's own (no writer of a party record's `+0x14` other than `func_02088e80` and the
snapshot restore `ov_017::021c6ca0` was read), and the battle's per-hit word write leaves no
observable state the port must replay before the exit. Tests:
`party::trail_tests::a_battle_knockout_writes_the_live_word_the_field_and_church_read`,
`tests/battle_rom.rs::a_battle_ko_writes_the_live_status_word_the_field_and_church_read`,
`app::fight::battle_status_tests::a_won_fight_leaves_a_fallen_member_down` and the church's
`a_resurrection_fills_hp_clears_poison_and_keeps_the_curse`.

### Chapter 2 coverage (`tests/battle_rom.rs`, `chapter_two_coverage_…`)

Monsters of `encfld`/`encbtl` for `F01` (20001) and the Hexagon floors (7102–7104), set battle 2
(Hexagoon, monster 300) and 26 (prologue: monsters 290 slime, 292 cruelcumber). All are AI mode 0
or 1 and a way rule the model has. Action by action, the kernel's verdict and the AI's:

| action | kind | monsters | kernel | targeting (mode 1 handler) |
|---|---|---|---|---|
| 1, 2 Attack | 1 | all | resolved | default pick |
| 9 Frizz | 1 | 7 firespirit | resolved | default pick (mode 0) |
| 546 | 1 | 300 Hexagoon | resolved | default pick (mode 0) |
| 225 Flee | 0 | 1, 4, 20, 23, 30, 32, 43, 56, 57, 63, 290, 292 | resolved (leaves, no rewards) | handler 112 |
| 236 medicinal herb | 2 | 23 | resolved | handler 66 |
| 41 Buff | 4 | 23 | resolved (defence +1) | handler 18 |
| 45 Accelerate | 5 | 20 | resolved (agility +1) | handler 26 |
| 59 Dazzle | 19 | 32 | resolved (dazzle, count 4) | handler 54 |
| 323 | 19 | 63 | resolved (dazzle, count 4) | handler 54 |
| 243 Weird Dance | 57 | 43 | resolved (MP damage) | handler 117 |
| 344 | 12 | 43 | resolved (calls for backup) | handler 116 |
| 364, 366 | 0 | 56, 43 | resolved (no effect) | default pick |

`tests/battle_rom.rs` plays each of these monsters to the end over 20 seeds
(`chapter_two_ways_play_to_the_end_over_twenty_seeds`), every chapter 2 monster that holds Flee
(`fleeing_monsters_leave_over_twenty_seeds`), and checks that Buff moved the defence level,
Accelerate the agility level and Dazzle the party's status. The party's Defend and an item are
checked by `defend_guards_for_the_round_and_an_item_is_reported`. The coverage test also asserts
that **no** action of the table is kind 3 and that the ROM's kind 3 records carry the sign in
`+0x30` (`the_attack_buff_records_carry_the_sign_and_the_blow_its_bit`): the attack buff cannot
reach a checkpoint or an oracle vector.

## The chapter 2 actions

Read on the European ROM in overlay 24 unless said. The kind dispatch is a table of
pointer-to-members at `data_ov024_021ff508` indexed by the action's kind (`+0x18` bits 5–11),
called once per target with the accuracy roll's answer (`param_7`) and the final damage; none of
these handlers draws.

| kind | handler (EU) | effect |
|---|---|---|
| 0 | `0x021da670` | nothing; for action `0xE1` (and `0x395`) it removes the combatant (below) |
| 1 | `0x021da9e0` | damage, riders (as before) |
| 2 | `0x021db3a4` | a heal (as before) |
| 3 | `0x021db5ec` | attack level `+0x30` held to ±2 (`func_0208776c`/`func_020877c0`, count 5 at `+0x6e`) |
| 4 | `0x021db7c0` | defence level `+0x30` held to ±2 (`func_020878b4`, count 6 at `+0x6f`) |
| 5 | `0x021db994` | agility level `+0x30` held to ±2 (`func_020879a8`, count 6 at `+0x70`) |
| 12 | `0x021dc2a0` | a call for backup: adds monsters (`func_0x02161380`), no HP change |
| 19 | `0x021dd534` | dazzle: `func_02088854` sets `+0x14` bit 6, count 4 at `+0x5f`, second count `+0x82` |
| 57 | `0x021e0bf4` | MP damage: the final amount, held under the target's MP, taken from it |

**Flee `0xE1`.** Action 225: kind 0, reach 1 (the actor), accuracy 100 unscaled, no range. The
kind-0 handler's `param_3 == param_2` arm, for action numbers `0xE1` and `0x395`, calls
`func_0x021554f4(battle, victim, victim, action, 0, 2)` — the defeat routine with reason 2 — sets
the status HP to 0 and `func_02088f68`. A fled monster is therefore gone for `CheckBattleEnd`
(`func_ov000_02157d3c`), worth no experience or drop (only `func_ov000_02155184` pays, and the
victory collects `kills`), and the battle is won when none is left. `Battle::has_fled` reports it.

**Oomph and Blunt (attack, kind 3).** Read on the European ROM
(`build/evidence/v4-attack-buff/attack-buff.txt`, `00c59e07ff6a`): the handler `0x021db5ec` takes
`+0x30` (Oomph 49 `+2`, Blunt 50 `−2`, Weakening Wave 159 `−1`, Double Up 173 `+2`, Gritty Ditty
196 `+1`, Air Pollution 559 `−1`), holds it to ±2 and calls the movable test `func_0208776c`
(entry `0x0208777c`; refuses a level already at the bound) then the write `func_020877c0` (entry
`0x020877d0`, the Ghidra name is a `0x10` below it: `clamp(level + step, −2, 2)` at `+0x58` bits
0–2, a count of **5** at `+0x6e`, the second count `+0x91` cleared, `+0x14` bit 10 `0x400`; a
level of 0 goes through `func_02087838`, entry `0x02087848`). The sign is therefore the action's
own `+0x30`, and one kind covers up and down. `UpdateCombatantAttack` (`ov_000::02155a50`)
recomputes from the **base** attack each time (never from the already-buffed word, so levels do
not compound) and stores `+0x8` = `(u16)((float)base × CalculateAttackBuffMultiplier(level))`,
truncated by `_ffixu`; the 16-bit store happens **before** the comparison with 999 (party) or
65535 (monsters), so only a product above 65535 could wrap instead of meeting the cap. The
multiplier (`CalculateAttackBuffMultiplier`, `0x020745fc`) is `1.0 + 0.25 × level` **both ways**
— 1.25 and 1.5 up, 0.75 and 0.5 down, so the second level is 1.5, not 1.5625 (defence's and
agility's neighbours are the ones with a sign arm).

The buff reaches a **range-0 blow** only through `+0x10` bit 9: `GetAttackBaseDamage`
(`ov_024::021e7bc0`) reads the base word (`+0x134` `+0x34`) unless that bit is set, where it reads
`+0x8`; an action with a range record takes neither word (its amounts come from `actdamage`). The
plain Attack carries the bit; 37 of the 141 blow records do not. The order for a blow is therefore
stat first, then `RoundUp` of `attack × 1.0f` (the `ResolveAction` context's `+0x1c` float, not
the record's `+0x1C`, which is the max-damage cap), `CalculatePhysicalDamage`
(`(attack − defence/2)/2`), and only afterwards the critical, the resistance, the weapon's element
and family, the guard, the needle, the metal rules and the combo — the buff never touches those
later steps. The critical's own term is the exception it does not reach either: the original reads
the **base** attack there (`0x021e6e2c`, for the plain Attack and `0xDB`/`0x1F9`) and takes the
greater of it × `between(0.95, 1.05)` and 1.2 × the buffed damage. The attack wears off on the
**same** table and rolls as defence and agility (`0x02182ad4` through `0x02158d68`, the `+0x91`
block of `func_ov000_0215858c`, which runs before `+0x92` and `+0x93`); its count runs down like
theirs (`func_ov000_021599f4`'s pair table `0x02182efc` gives 4 at `+0x91`). No chapter 2 way is
kind 3 (`tests/battle_rom.rs`'s coverage test), so the route and the 306 oracle vectors cannot
move.

**Buff and Accelerate.** `+0x30` is 1 on both (action records 41 and 45). `func_02087860` /
`func_02087954` refuse a level already at the action's bound, else `func_020878b4` /
`func_020879a8` store `clamp(level + step, −2, 2)`, a count of 6, and the flag `+0x14` `0x800` /
`0x1000`; a level of 0 clears it. The multipliers are
`CalculateDefenseBuffMultiplier`/`…Agility` (Unlicense decompilation): `1 + 0.5 × level` up,
`0.5` at −1 and `0.25` at −2; `UpdateCombatantDefence`/`…Agility` (read at `0x02155af4` and
`0x02155b98`) store `(u16)_ffixu(base × multiplier)`, truncated like the attack's, and initiative
scores the buffed agility. **[open, `v4-attack-buff`]** the model's `round_up` on those two stats
rounds a `.5` up where the ROM's `_ffixu` truncates; whether a chapter 2 value reaches a `.5`
product is not measured here (it can move a route checkpoint, and the oracle replay is
status-free), so aligning it is left to its own batch. The counts run down per action (below).

**Dazzle.** `func_02088854` sets `+0x14` bit 6, a count of 4 at `+0x5f` and clears the second
count `+0x82`; the handler stores `+0x30` at `+0x22` bits 6–8, a cosmetic sort. While the flag is
set, `RollAccuracy`'s last step throws `NextRandomMax(8)` for an action carrying `+0x10` bit 3
(the plain Attack, Dazzle's own record included) and misses under 5 — read at `0x02156a90` in the
EU decompilation, and the die is drawn **only** when the striker is dazzled.

**Weird Dance, kind 57.** `func_ov024_021e0bf4`: the amount the resolver computed (range 43, 2 ± 1,
capped at 5) is held under the target's MP and taken from it; no HP change, no draw. The record
carries element 12, its landing resisted by 12, 100 accuracy and the combo bit.

**A call for backup, kind 12.** `func_ov024_021dc2a0`, on a landed pass, asks
`func_0x0215fb54` for the monster numbers the action calls (its own kind by default), tests each
with `func_0x02162d88`, then adds each with `func_0x02161380` while the battle holds fewer than
five monsters — eight for the battle whose monster is 266 (`0x021f4764`). Handler 116 refuses the
way when the count is reached. The added monster's HP is drawn by `InitMonsterBattleStatus`
(`func_02089630`) from the world's generator: **[hypothesis]**, the call into it was not read; the
model draws from the world generator and clones the caller's record.

**Actions 364 and 366 (kind 0).** Nothing: opening lines 350 and 354 ("is just fluffing
around"), no range, reach the actor. The resolver still computes an amount for the landed pass
(base amount's draws and the coin), which the kind-0 handler ignores.

### Targeting handlers 18, 26, 54, 66, 116, 117

Read in the European decompilation; all are `func_ov024_…` in overlay 24.

- **18 Buff** (`0x021eee68`, waiting for `func_02087860`): the caller's own standing side whose
  defence is below `0xffff` and whose level is below 2; one by `NextRandomMax(count)`
  (`func_ov024_021ed890`).
- **26 Accelerate** (`0x021ef7b8`): the same for agility below 999 and level below 2.
- **54 Dazzle** (`0x021f1198`): every standing party member (`func_0x0215e9fc(…, 4, 1)`), usable
  while one of them lacks `+0x14` bit 6 (`func_ov024_021df6ec` tests it).
- **66 medicinal herb** (`0x021f1c64`): one of the caller's own side below half its HP
  (`func_ov024_021db358` returns HP / maximum), by `NextRandomMax`. **[hypothesis]** the
  comparison's direction: Ghidra loses it (`_fgeq`), the herb on a wounded ally is the only
  reading that makes sense.
- **116 a call for backup** (`0x021f45c8`): the caller itself, while the battle holds fewer than
  five monsters (eight for monster 266); the group-record tests run first.
- **117 Weird Dance** (`0x021f4768`): a party member with MP left, then `func_ov024_021ed8c0`'s
  weighted picks by the hit code (one pick for 0 and 10; several are refused). Action 243's hit
  code is 0 or 10 in practice (the whole-battle test picks it).

### Defend, guard level and items

`Command::Defend` sets the member's guard level to 1 at the command phase
(`func_ov024_021e57c0`, reached through the action's sub-effect table `0x021ff3f8`, entry 2;
action 3 "Defend", kind 0, reach 1); `func_ov000_0215e6e8` clears it for everyone at the round's
end. `CalculateFinalDamage` applies `[1.0, 0.5, 0.1, 0.0][level]` (table `0x020e88c0` in USA, `0x020e88d0` in EU) to an
action carrying `+0x10` bit 4 — the plain Attack, Frizz and Crack among 243 of the 681 — **before**
the 0-or-1 coin, whoever struck. No link between the guard level and the monsters' pick weights
was found: the weighted pick (`func_ov000_02154f30`) halves a member's weight under status
`0x8000000`, not `+0x21` (**[unknown]** what sets `0x8000000`). **[hypothesis]**: Defend costs no
turn record and no draw, since the stance is taken up as the round begins; the command code was
not read.

`Command::Item` resolves an item's action like any action and emits `Event::ItemUsed { who,
action }`. The item comes from the list the Items menu built — the acting member's **held
items**, then their worn equipment (below) — never the party bag: the battle's item command
carries the list index, and `ResolveAction` (`ov_024::021eb5d0`, EU
`0x021ed724..0x021ed7e4`) maps the actor's command entry (`battle + 0x3760`, through
`ov_000::02160130`/`ov_000::02160f08`) to that index and calls the "use an item" helper
`func_020ddb38` (EU `0x020ddb48`), which clears a held slot for a tool through `func_0208386c`
(EU `0x0208387c`). The battle command UI builds its item list from the member's item entries
(`func_ov000_0217ae90` case 4 → `func_ov000_02171c04`), never from the bag. A public rule
states the same for the series: items in the bag cannot be used during battle (DQ Wiki,
*Bag*, <https://dragonquest-wiki.com/Bag>: "Items in the bag cannot be used during
battle"). `dq9-app` therefore lists `Character::held_items` then the worn records, keeps the
held row's slot (duplicates included), and spends exactly that slot when the engine reports
`ItemUsed` **and** the use changed something (below); a worn row spends nothing.

**Which uses spend the item.** Two tests, in this order.

1. The item record's `+0x08` word, bit 19, is the "used up" flag: the AI reads it to score an
   item that is consumed (`func_ov024_021f7478`, `(word & 0xfffff) >> 0x13`), and the helper
   clears the held slot only when it is set. It is set exactly on the consumable tools and on
   the prayer ring (18023, an accessory that breaks when used). Measured on the EU tables over
   all 1,178 records (`build/evidence/j4-battle-held-items/item-flags.txt`, `755490182234`):
   46 of 234 tools and 1 of 52 accessories set it; every weapon, shield, helm, armour, glove,
   legwear and other accessory leaves it clear, including the weapons and shields with a
   battle action (cautery sword 20010, brain drainer 21010) and the reusable tools (sage's
   stone 22035, mimic stone 22125, blarney stone 22126). Consumables such as the medicinal
   herb (22000) set it. The field item use (`func_020ddb38`, category 8–10) clears the chosen
   held slot the same way.
2. The use changed something. `ResolveAction` gates the helper on its applied counter
   (`context + 0x14`) being at least 1, and each kind handler raises that counter only on a
   real change: kind 1 damage (`ov_024::021da9e0`) on a blow of at least 1; kind 2 heal
   (`ov_024::021db3a4`, EU `0x021db4e4..0x021db514`) on HP actually restored, or on a rider
   result when the restored amount is 0 (riders are not modelled); kind 7 cure
   (`ov_024::021dbc64`) only when a status was actually cured; kind 18 revive
   (`ov_024::021dd278`) only on a fallen target. So a herb on an ally at full HP, a revive on
   a living ally and an antidote with nothing to cure all **keep** the item; the same herb on
   a wounded ally spends it; a multi-target use spends it when at least one target changed.
   `dq9_core::battle::item::effect_applied` reads the same condition from the outcome's HP and
   MP totals. Kinds that move only a status or restore MP (4, 5, 6, 19, 26) are not visible
   there, but the resolver refuses them; among the 47 used-up EU records, 16 carry kind 2
   (healing) and none carries kind 1 or 57, the only other kinds the resolver applies, so the
   predicate covers every reachable item.

Evidence: `build/evidence/j4-item-spend/ghidra-consumer.txt` (`d9721f00c2de`),
`ghidra-kind-handlers.txt` (`1733a78059a5`) and `ghidra-resolve-tail.txt` (`bc31e380cfec`);
`route-before-*`/`route-after-*` checkpoints are byte-identical (`8ce4af30e497`); permanent
tests `crates/dq9-core/tests/battle_item.rs` and the app's held-herb tests. The field notes
that used to call `func_ov017_021d0164` the battle consumer were wrong: that is an event-script
native (ov_017 native table entry at `0x021d823c`) that clears a held item from a script, not
the battle path.

#### Using a worn item

The Items list is not held tools only. `func_ov000_0217ae90`'s Items row (case 4) calls
`func_ov000_02171c04`: it counts the list's leading tool entries (`menu+0x3f0`, records whose
category nibble is above 7 up to the first that is not), clears the rest, and appends every
worn equipment record of the acting member. The eight live equipment slots are read in the order
of the 8-byte table the two list helpers point at (`ov_000::02183380`, `08 09 07 00 05 01 06
0a`); for each, a non-null record with a positive id and a category below 8 is appended through
`func_ov000_02171b68`. So the Items menu is **the held tools first, then the worn entries**, and
`func_ov000_02171d90` (confirm, by item id) searches the worn slots first and returns that record;
only when the id is not worn does it fall through to the held/bag lookup. The action is then the
record's `+0x16` battle action, exactly as for a held tool (`func_ov000_02171ffc` after the
`+0x1c == 4` test). The Items cursor's confirm (`func_ov000_02171e60`) looks that number up in the
battle's action table (`func_020797dc` then `func_02079e2c`) and refuses the row when the lookup
returns 0 (it moves to state `0xe` with message 5). 1,103 of the 1,178 records carry **252** in
`+0x16`, the app's `NO_ACTION` (every worn piece of the new-game set included): a use that does
nothing. Whether the original's table (the object at `0x02108e10`, constructed by
`__sinit_020e60f8`) registers the empty action 252 is **[unknown]**; if it does, the target-mode
helper (`func_ov000_02171210`: its `+0x08` bits 8–9 are 2 and `+0x14`'s high nibble 1) sends the
row to the monster target list and resolves a kind-0 action, i.e. a turn spent for nothing
(**[hypothesis]**). The app lists only a worn row whose action the kernel models, as it already
lists only a held item that names one; the no-op rows are omitted. The drawing distinguishes the
two halves only by a layout tag, `<W=3>` for an equipment row and `<W=8>` for a tool
(`func_ov000_0217979c`, `func_02041acc`) and an empty prefix (`str_btl` 19, `<E>`); the names are
not decorated.

The consumer never takes a worn entry. `func_020ddb38` (EU `0x020ddb48`) first tests the
record's used-up bit (`func_020ddb20`, EU `0x020ddb30`, `+0x08` bit 19) and then clears a held
slot only for a category 8–10 record (`func_0208386c`, EU `0x0208387c`, slots 0–7). Equipment
(0–7) falls through with no removal, so a worn item used from Items stays equipped. Its
`param_2` is the **list index** (`ResolveAction` reads it at `ov_024::021ed7d8`), which is the
held slot for a tool only because the tools lead the list. The one exception is the prayer ring
(18023, EU constant at `0x020ddcc8`), the only equipment record with the used-up bit: the
equipment branch draws `NextRandomMax(100)` and, below 25, clears live equipment slot 10 (the
accessory, `func_02083738` case 7) — a break with a 25 % chance, not a held-slot removal. Its
action 397 is kind 26, which the resolver refuses, so the app never reaches that draw.
`dq9_core::battle::item::clears_held_slot` is the category test; the app lists the held rows
first, then a worn record whose action the kernel models, and spends a held slot only.

Measured on the EU tables over all 1,178 records: 75 carry a battle action — 39 equipment
(27 weapons, 11 shields and the prayer ring) and 36 tools; the other 1,103 carry 252. The
cautery sword (20010) is action 369, a kind-1 blow; the celestial costume (13007) carries 252.
Evidence: `build/evidence/j4-battle-worn-items/item-actions.txt` (`3162cbffaa58`); the
decompilations `menu-builder.txt` (`a7b2629fa4df`), `menu-append.txt` (`cf67d88ffdb0`),
`menu-helpers.txt` (`09522571937d`), `item-select.txt` (`0fee1cd4ce5b`),
`item-list-view.txt` (`9f4166bc5450`), `consumer-held.txt` (`7ea2a57f3355`) and
`consumer-helpers2.txt` (`eaf1a2f59d9b`); `route-before-*`/`route-after-*` checkpoints are
byte-identical (`8ce4af30e497`); permanent tests
`crates/dq9-core/tests/battle_item_rom.rs` and the app's two worn-item tests.

A member who falls before its turn produces no `ItemUsed`: the reservation is dropped at the
next command phase and the held slot stays. Cancelling or reselecting a command releases the
reservation likewise. The population path is now read (`func_ov000_02171c04`, above); the bag is
never read or changed by the app's battle item path. **[unknown]** why the confirmation singles
out action 522 (Electro Light), which no item record carries.

### Accuracy with statuses

`RollAccuracy` (`func_ov000_02156648`) draws `NextRandomMax(100)` first whatever the accuracy;
then a party member's trait die of four (refused); then, for a scaling action, a monster's
`+0x14` bits 0–6 times the target's resistance to the landing element `+ 0.5f`, truncated; then
the dazzle die of eight (only while dazzled); it lands under the accuracy. A party member's
scaling accuracy (a stat-scaled or drawn value) stays `Unsupported::AccuracyScaling`.

### The five statuses (batch `battle-statuses`)

Sleep, paralysis, confusion, poison/envenomation and the lost turn, read on the European
decompilation and the EU tables (`arm9.c` `func_02088…`, `ov_000.c` `0215833c`/`0215858c`/
`021599f4`/`0215a23c`, `ov_024.c` kinds 6–27, EU addresses; the overlay ones equal the USA's).
`Status` in `battle/round.rs` carries them; action kinds 6, 7, 8, 9, 10, 20, 21, 24 and 27 are
modelled; `Fighter` copies the sleep/confusion flags for the wake roll and `Action` carries the
records' party accuracy fields and the rider short.

**Application.** Four status actions are kind handlers reached through `RollAccuracy`
(`ov_000::02156648`): their records carry `scales = 1`, a party accuracy range (`+0x14` bits
7–13 and 14–20) and a landing element; the chance is `party accuracy (interpolated by magical
might or mending between `+0x04` bits 12–31 when `+0x10` bit 14/15 is set, or drawn between
the two bounds) × target resistance (`func_ov000_02156b38`, status `+0x3e + element − 1`) +
0.5`, truncated; a monster uses `+0x14` bits 0–6. The status resistance elements are 10 sleep
(`+0x47`), 13 confusion (`+0x4a`), 16 poison (`+0x4d`) and 17 paralysis (`+0x4e`), matching the
records' `+0x18` bits 27–31 (`resist_element`).

| kind | handler (EU) | rule |
|---|---|---|
| 6 poison | `ov_024::021dbaf4` | `+0x30` under 1: `func_020885e0` refuses the dead, tension max and an already envenomated target, sets plain poison (`func_02088624`); `+0x30` 1 or more: `func_02088540` refuses dead/tension max and sets envenomation (`func_02088560`), overwriting plain poison. |
| 7 cure poison | `ov_024::021dbc64` | landed: either poison cleared (`func_02088644`); only when one was set (the applied counter). |
| 8 sleep | `ov_024::021dbd84` | `func_0208830c` refuses dead, paralysis and tension max; `func_02088338` clears tension, lost turn and guard, sets `+0x5d` count 1, `+0x80` second 0, bit 4. |
| 9 wake | `ov_024::021dbf18` | landed sleeper woken (`func_02088390`: count, second and bit 4 cleared). |
| 10 lost turn | `ov_024::021dc0b8` | landed, dispatches rider 1 (`ov_024::021e2bd0`); on kind 10 there is **no** chance or resistance test. `func_02088418` refuses dead, tension max except actions `0x1FC`/`0x20F`, paralysis and the same source kind; `func_02088474` clears guard, tension (maximum too on those two) and any old lost turn, sets bit 19 and the source (`+0x22` bits 2–5, the action's `+0x32` short, 2–8). |
| 20 cure paralysis | `ov_024::021dd6f0` | landed: `func_020882dc` clears bit 3, `+0x5c` and `+0x7f`. |
| 21 confusion | `ov_024::021dd828` | `func_020883ac` refuses dead and tension max; `func_020883cc` clears guard and sets `+0x5e` count 3, `+0x81` second 0, bit 5 (set anew on one already confused). |
| 24 paralysis | `ov_024::021ddc80` | `func_0208824c` refuses dead and tension max; `func_0208826c` clears tension, lost turn, sleep, confusion and guard, sets `+0x5c` count 3, `+0x7f` second 0, bit 3. The handler zeroes the message for action 915 (`uRam021dde04` = 915). |
| 27 cure confusion | `ov_024::021de124` | landed: `func_020883fc` clears bit 5, `+0x5e` and `+0x81`. |

The other status clearers in the code are the cure-all (`func_ov024_021eae14`) and the
resurrection's poison clear; those kinds are still not modelled.

**Rousing.** `func_ov000_02157288`, after a kind-1 blow that dealt damage with `+0x10` bit 11,
always spends `NextRandomMax(100)`: asleep rouses a party member with 1.0 and a monster with
0.5 (`func_02074968`), else confused 0.5 and 0.25 (`func_02074978`), otherwise 0; on a success
sleep and confusion are both cleared (`func_02088390`, `func_020883fc`). `ActionOutcome::roused`
reports it and `Battle::resolve` clears the two statuses.

**Turn start and actions.** `func_ov000_0215833c` draws `NextRandomMax(100)` for every actor
(the port's existing status die) and, in priority order paralysis (`+0x7f`), sleep (`+0x80`),
confusion (`+0x81`), takes the active status whose second count is above 0 one less and, when
the table by the decremented count is above `draw / 100`, clears it and spends the turn on its
own line (actions 900 paralysis, 901 sleep, 938 confusion). Paralysis and confusion read
`0x02182ad4` (`1.0, 0.875, 0.75, 0.625`), sleep reads `0x02182bd4` (`1.0, 0.875, 0.625,
0.375`). `func_ov000_02155f9c(actor, 0)` takes the turn away from a paralysed, sleeping or
lost-turn actor (action `0x1F7`, 503); a lost turn marks `+0x3b` bit 1 and the tick
`func_ov000_0215858c` clears bit 19 after that action, so it lasts one turn. A confused actor
draws its action with `func_ov000_0215f67c`: `NextRandomMax(2)`; when 0 and at least two of its
side stand, action 219 (`0xDB`, the Attack at another standing ally — the party's reach-8 pick
`func_ov000_02153f98` excludes the actor, the monster's `02153d78`); otherwise `NextRandomMax(4)`
among 221 `0xDD`, 915 `0x393`, 222 `0xDE`, 918 `0x396` for the party, or 221/915/222/916
`0x394` plus 917 `0x395` (Flee) for a monster where `func_020a3694` allows flight
(`!set_battle`). Action 917's kind-0 handler removes the combatant like `0xE1`.

**Run-down and the round's end.** `func_ov000_021599f4` takes one pass off the first active of
paralysis, sleep and confusion (in that order), and at 0 starts its second count at 4; the
attack/defence/agility/dazzle run-down is unchanged. `func_ov000_0215e6e8` clears the guard and
calls `func_ov000_0215a23c`: only **envenomation** is tolled in battle, `max_hp >> 4` held to
1..=999 (`iRam0215a888` = 999), for the standing party and monsters; plain poison has no toll in
the battle code (only cures, the AI and Victimiser's damage handler 13 read it). The end is
checked again after the toll (`Battle::round_end_poison`).

**Tests.** `battle/flow_tests.rs`: `the_status_kinds_apply_and_their_cures_clear_them`,
`poison_weak_and_strong_follow_the_gates`, `b13_the_five_statuses_respect_the_tension_maximum`,
`status_turns_skip_and_wear_off_at_the_turn_start`, `a_lost_turn_lasts_one_turn_and_clears_after_it`,
`confusion_targets_another_party_member`, `envenomation_tolls_a_sixteenth_and_caps_it`,
`the_wake_roll_rouses_sleep_and_confusion_with_the_sides_chances`,
`party_scaling_accuracy_uses_magical_might_and_resistance`; real ROM:
`tests/battle_rom.rs::the_five_statuses_apply_and_clear_on_the_chapter_two_rom`. The 306 oracle
vectors are unchanged (`tests/battle_oracle.rs`).

**What remains open.** Rider-based added effects on kind-1 blows (riders 4 poison, 7 sleep, 10
confusion, 11 paralysis, 1 the lost turn's chance and `+0x4c` resistance) and the same riders
on kinds 3/4/5/9 are refused/absent; the weapon/equipment `func_ov024_021e4c04` added effects
and the curse lost-turn roll stay absent; the cured-status kinds outside these (Mens Sana,
cure-all, resurrection) stay unmodelled; action 915's stuck-in-place quirk is modelled through
its kind-24 record; the status messages are not emitted.

### Statuses' run-down

`func_ov000_021599f4` takes one off every count held on each of its holder's passes; at 0 the
second count is the pair table's value for that status (`0x02182efc`, 4 for attack, defence,
agility and dazzle; the `mov r1, #4` literal belongs to the function's first, three-status loop).
The wear-off `func_ov000_0215858c` runs just before it on the same pass: after the tick's
mandatory `NextRandomMax(100)`, each status whose second count is running takes one off it, draws
`NextRandomMax(100)` and is cleared where the chance by the **decremented** count is above the
draw. Two tables, each four floats, reached through a pointer and indexed 0 to 3 (the first of
the four rolls reads index 3, the last index 0):

| statuses | pointer | table | rolls |
|---|---|---|---|
| attack, defence, agility | `0x02158d68` | `0x02182ad4` | 62.5 %, 75 %, 87.5 %, 100 % |
| dazzle | `0x02158d6c` | `0x02182bd4` | 37.5 %, 62.5 %, 87.5 %, 100 % |

Both tables read on the European ROM (`build/evidence/j4-audit-fixes/rom-wear-off-tables.txt`,
`cdc2df1cee2d`): the pointer array sits in overlay 000's image, the floats in its data, and the
disassembly's `ldr r2, [pc, #…]` operands name the two pointers. The tick's blocks run in the
order `+0x8e`, `+0x9e`, `+0x8f`, `+0x90`, `+0x91` (attack), `+0x92` (defence), `+0x93` (agility).
Dazzle's values are the page's 38/63/88/100 once rounded, so the two sources agree. A defence or
agility level therefore holds six of its holder's passes, an attack five (its write sets 5 at
`+0x6e`); the model's counts and second counts are in `Status` (`WEAR_OFF_CHANCE` and
`DAZZLE_WEAR_OFF_CHANCE`); the regression tests are
`wear_off_rolls_by_the_decremented_count_and_dazzle_has_its_own_table` and
`the_attack_level_wears_off_on_its_twins_rolls`.

**Correction, 2026-11-17** (EU decompilation of `0x0215858c`,
`build/evidence/j4-encyclopedia-audit/ghidra-status-tick.txt`, `8078738699e2`): the routine reads
**two** chance arrays, `0x02158d68` for attack, defence and agility and `0x02158d6c` (four bytes later) for
dazzle, and it decrements the second count *before* indexing it. With a second count of 4 the four
rolls are therefore `T[3]`, `T[2]`, `T[1]`, `T[0]` — `0.625, 0.75, 0.875, 1.0` if `T` is read
ascending by remaining count (the page's 63/75/88/100), and dazzle's own array gives
37.5/62.5/87.5/100 (the page's 38/63/88/100). Until `j4-audit-fixes` (`ed0974b`) the model had
one array keyed one index late (rolls 75/88/100/100, dazzle reusing the defence table); it now
holds `WEAR_OFF_CHANCE` and `DAZZLE_WEAR_OFF_CHANCE`, both read on the ROM (above), indexed by the
decremented count.

## The damage handlers past slot 0 (batch `j5-damage-handlers`)

Inventory of the 66 ids 1–66 of the damage-handler table behind `DispatchDamageHandler`
(`ov_024::021da55c`, `func_ov024_021da55c`). **Read only: no code changes, nothing here is
modelled**; the kernel still refuses every `damage_handler != 0` (`Unsupported::DamageHandler`).

**How to re-read it** (the next batch can check any row this way):

- **The field.** Action record `+0x18`, `(word & 0x7ffffff) >> 18` (`actdt_*` `+0x18` bits 18–26,
  `docs/re/battle-data.md`). The dispatcher refuses an id `>= 0x43` and an id whose entry is null.
- **The call.** `ResolveAction` (`ov_024::021eb5d0`) calls it at `0x021ec534`, once per target that
  passed the accuracy roll, **whatever the action's kind**, right after `GetAttackBaseDamage`
  (`bl 0x021e7bc0` at `0x021ec504`): `handler(this, actor, target, n, record, B)`, `B` the amount
  `GetAttackBaseDamage` returned, and the handler's return value is the amount that goes on (the
  rank falloff, then `CalculateFinalDamage`; "The several-target falloff" above). `this` holds the
  battle object (`*this`, the same pointer `NextRandom*` takes as the generator) and `n` is the
  length of the action's target list after `ov_024::021e8dc0` repeated it per hit (**[inferred]**:
  the decompiled `uVar15`, passed as the fifth argument).
- **The table.** `0x021ff1e0` in the overlay's data: 67 entries of two words, an ARM
  pointer-to-member (function address, `this` adjustment; every adjustment is 0 and every address
  is even, so the call is a plain function). The dispatcher's literal pool is `0x021da638` (the
  once-only guard, in `.bss`), `0x021da63c` (a pair copied over entries 0, 46, 51 and 53 on the
  first call: it is `0, 0` on the ROM, the entries were already null) and `0x021da640` (the
  table). Read from the overlay's bytes (`build/rom/overlays/ov_024.bin`, loaded at `0x021d8a40`,
  `layout.json`), not from a RAM state: none of the 29 local melonDS states holds `ov_024`
  (0 hits at `0x021da55c`), so the table in a running battle is **not** checked against RAM.
  It is consistent with three actions whose multiplier is published independently of this read:
  Dragon Slash, Falcon Slash and Multifists (`encyclopedia-audit.md`, A5) carry handlers 1, 9
  and 11, whose ×1.5 / ×0.75 / ×0.5 are the table's, and Metal Slash, Metalicker and
  Quadraslash carry 2 and 66 as the refusal list above says.
- **Entries.** All 67: ids 0, 46, 51 and 53 are **null**; the 63 others are function starts of
  `re/functions.txt`, all in `ov_024` (`0x021d8a40`–`0x021da47c`, in table order). Ids 4, 37 and 64
  are reached by **no** action; 570 of the 681 actions carry 0 and 111 carry a handler
  (one of 60 distinct ids).
- **Actions.** Counted over `actdt_a_en.nat` (63 records) and `actdt_b_en.nat` (618), extracted
  with `cargo dq9re gp2 data/prm/actdt_{a,b}.gp2 --out <dir>`; every handler id lies in `actdt_b`.
  Action names are the English record's.
- **A second reader of the same field.** `ov_024::021f736c`, called by `ov_024::021fa7ec`, indexes
  a pointer table at `0x021ffda4` by the same bits (refusing an id above `0x41`) and fills a
  minimum/maximum estimate (`+0x1c`, `+0x20`) from `+0x14`, `+0x18`: it mirrors the multipliers
  for ids 1–4, 7, 9–34, 47, 64 and 65 (its non-null entries; `mirror.txt`). It reads like the
  AI's expected-damage estimate, but it was **not read** beyond the spot checks below, so its
  purpose is **[unknown]**. The spot checks agree with the handlers: ids 3 and 7 ×1.25, 4 and 9
  ×0.75, 47 `5 + L/4`, 64 `max(2L, 35)` (the `max` below), and id 2 gives 2 / 1 on a metal body.
  They differ in one place: id 65 adds the whole stat `S`, the handler adds a quarter of it.

**Notation.** `B`: the amount handed in (a stack argument). "×k": `trunc(k × (float)B)` (`_fflt`,
`_fmul`, `_ffix`, toward zero), all in `f32`. `L`: the actor's level: a party member's is the
`u16` at `[member + 0x16c + 2 × [member + 0x950]]` (`func_ov000_02153710`: the member object is
`[combatant + 0x150]`), a monster's is `mon_data` `+0x0A` bits 0–6 through `func_ov000_02159dbc`
(which returns the grotto's level in a treasure-map grotto; not followed). `U(a, b)`: one
`NextRandomFloatBetween` draw on the battle generator (`0x02074398`; two draws are two
calls, in the order written). "Family n": `func_ov000_02156068(battle, target, n, 0)`, the target's
`mon_data` `+0x0A` bits 7–10 equal `n` (a party member never matches); the family names are
**[unknown]** (the action names hint at slimes for 0, dragons for 2 and plants for 5 only).
`max(a, b)`: with a floor `b`. "Actor" / "target" are the combatant objects of the 2nd / 3rd
argument; the live record is `[combatant + 0x138]`: `+0x00` HP, `+0x02` MP, `+0x04` maximum HP,
`+0x06` maximum MP (**[inferred]**: `+0x02` is the MP the cost is taken from, `ov_000.c:4965`, and
`+0x06 <= +0x02` refuses a refill, `ov_000.c:3028`), `+0x08` attack, `+0x0A` defence (the buff
words of "Oomph and Blunt"). When the actor or a party actor's member record is missing, every
handler that reads it returns `B` (the asm: `ldreq r0, [sp, #…]`). `_fls(a, b)` (`0x0200c088`)
sets the carry iff `a < b` and the handlers follow it with `movlo`, so the pattern is
**`max(a, b)`, a floor**, not a cap (`0x0200c0b0`–`0x0200c0c4`; handler 43's real cap uses `_fgr`,
`0x0200bfc4`, with `ldrhi`).

Column "read": `asm` = the disassembly (`handlers.asm`) was read for this row, `dec` = the
decompilation only (`handlers-decomp.txt`), whose float results Ghidra drops but whose shape,
constants and literal pools are the same in every handler of one class.

| id | EU address | actions (number, name) | effect | read |
|---:|---|---|---|---|
| 1 | `0x021d8a40` | 63 Dragon Slash | family 2 target: ×1.5, else `B` | dec |
| 2 | `0x021d8a84` | 64 Metal Slash, 126 Metalicker | metal body target (`+0x0A` bit 12): `B + 1`, else `B` | asm |
| 3 | `0x021d8ab4` | 65 Miracle Slash | ×1.25 | dec |
| 4 | `0x021d8ad8` | none | **no action.** `CalculatePhysicalDamage(trunc(0.75 × actor attack), target defence, battle)` truncated (live record `+0x08`, `+0x0A`); `B` ignored | dec |
| 5 | `0x021d8b68` | 244 | actor's base attack (`[combatant + 0x134] + 0x34`) × `U(0.85, 0.95)`; `B` ignored | dec |
| 6 | `0x021d8bc8` | 245 | ×2.5 | dec |
| 7 | `0x021d8bec` | 15 actions: 90, 235, 306, 307, 308, 309, 310, 311, 312, 313, 314, 315, 316, 317, 557 | ×1.25 | dec |
| 8 | `0x021d8c10` | 28 Magic Burst | actor's MP at the action's start (`[battle + 0x8e54]`) × 1.5, or × 1 when the **actor's** live record `+0x18` bit 9 is set (**[unknown]** what that bit is); `B` ignored | asm |
| 9 | `0x021d8c70` | 66 Falcon Slash, 69 Mercurial Thrust, 100 Hardclaw, 539 Double Trouble | ×0.75 | dec |
| 10 | `0x021d8c90` | 70 Cattle Prod | family 1 target: ×1.5, else `B` | dec |
| 11 | `0x021d8cd4` | 7 actions: 71, 73, 107, 131, 134, 143, 292 | ×0.5 | dec |
| 12 | `0x021d8cf4` | 76 Fly Swat | family 3 target: ×1.5, else `B` | dec |
| 13 | `0x021d8d38` | 77 Victimiser | target poisoned (either level of `+0x22` bits 0–1 under `+0x14` bit 1) or paralysed (`+0x14` bit 3): ×1.5, else `B` | asm |
| 14 | `0x021d8dac` | 79 HP Hoover, 89 Schadenfreude | `B` unchanged | dec |
| 15 | `0x021d8db4` | 80 Persecutter | target asleep (`+0x14` bit 4) or confused (`+0x14` bit 5): ×2, else `B` | dec |
| 16 | `0x021d8e18` | 86 Lashings of Love | family 11 target: ×1.25, else `B` | asm |
| 17 | `0x021d8e60` | 91 Serpent's Bite | ×2 (`B << 1`) | dec |
| 18 | `0x021d8e6c` | 93 Deliverance | family 8 target: ×1.5, else `B` | dec |
| 19 | `0x021d8eb0` | 95 Crushed Ice, 125 Firebird Throw, 542, 804 Have a Ball | ×0.3 | dec |
| 20 | `0x021d8ed4` | 98 Can Opener | family 7 target: ×1.5, else `B` | dec |
| 21 | `0x021d8f18` | 99 Flailing Nails | `B × U(0.1, 0.5)` | asm |
| 22 | `0x021d8f4c` | 105 Water Slaughterer | family 12 target: ×1.5, else `B` | dec |
| 23 | `0x021d8f90` | 110 Poplar Toppler | family 5 target: ×1.5, else `B` | dec |
| 24 | `0x021d8fd4` | 111 Parallax | ×1.3 | dec |
| 25 | `0x021d8ff8` | 8 actions: 117, 172, 249, 276, 277, 279, 280, 538 | ×1.2 | dec |
| 26 | `0x021d901c` | 118 Monster Masher | family 6 target: ×1.5, else `B` | dec |
| 27 | `0x021d9060` | 122 Power Throw, 551 | ×0.8 | dec |
| 28 | `0x021d9084` | 123 Ooze Bruiser | family 0 target: ×1.5, else `B` | dec |
| 29 | `0x021d90c8` | 127 Gigathrow | `(125 + 2L) × U(0.85, 1.15)`; `B` ignored | asm |
| 30 | `0x021d9174` | 129 Flutter Disaster | family 4 target: ×1.5, else `B` | dec |
| 31 | `0x021d91b8` | 132 Hallowed Arrow | `B` unchanged | dec |
| 32 | `0x021d91c0` | 141 Wind Sickles | family 10 target: ×1.5, else `B` | dec |
| 33 | `0x021d9204` | 142 Knuckle Sandwich, 174 Blind Man's Biff, 540, 541 | ×1.5 | dec |
| 34 | `0x021d9224` | 145 Miracle Moon | `B × 4 / (n + 1)` (integer division, `_s32_div_f`), `n` the handler's 4th argument, the length of the action's expanded target list (**[inferred]** from the decompiled `uVar15`) | asm |
| 35 | `0x021d923c` | 148 Body Slam | stores `trunc(0.8 × actor HP) + 2` at `[battle + 0x8e38]` (read by `ov_024::021e57e0` as a hit on the actor) and returns `trunc(0.8 × target HP)`; `B` ignored | asm |
| 36 | `0x021d92d0` | 175 Double-Edged Slash | ×1.5 | dec |
| 37 | `0x021d92f0` | none | `B` unchanged | dec |
| 38 | `0x021d92f8` | 233 | ×0.7 | dec |
| 39 | `0x021d931c` | 287 | actor's maximum HP (`+0x04`) × `U(0.2, 0.3)`; `B` ignored | dec |
| 40 | `0x021d937c` | 288 | actor's maximum HP × `U(0.4, 0.6)`; `B` ignored | dec |
| 41 | `0x021d93dc` | 290, 550 | `2.5 · L × U(0.9, 1.1)`; `B` ignored | dec |
| 42 | `0x021d947c` | 294 | `3 · L × U(0.9, 1.1)`; `B` ignored | dec |
| 43 | `0x021d951c` | 300 Thin Air, 477 Autograph, 549 | `a = min(30 + 2L, 150)`, amount `a + a × U(−0.1, 0.1)`; `B` ignored | asm |
| 44 | `0x021d95e0` | 27 Kamikazee (kind 35) | `NextRandomMax(2)`: 0 → `trunc(0.99 × target HP)`; otherwise sets `[battle + 0x8e94] = 1` and returns `0xFFFF`; `B` ignored | asm |
| 45 | `0x021d9654` | 72 Thunder Thrust, 112 Hatchet Man | `NextRandomMax(2)`: 0 → actor's base attack (`+0x134`→`+0x34`) × `U(0.95, 1.05)`, otherwise **0**; `B` ignored | dec |
| 46 | — | none | **null**: no handler | dec |
| 47 | `0x021d96d0` | 469 Drain Magic, 501, 916 (kinds 28, 0) | `trunc(5 + L / 4)`; `B` ignored | asm |
| 48 | `0x021d974c` | 514 Spelly Breath (kind 26) | actor's maximum MP (`+0x06`) × `U(0.2, 0.5)`; `B` ignored | dec |
| 49 | `0x021d97a8` | 266 Hellfire, 543 | `a = (70 + L²/22) × (1 + U(−0.1, 0.1))`, amount `max(a, 180 × U(0.9, 1.1))`; `B` ignored | asm |
| 50 | `0x021d98b8` | 270 C-C-Cold Breath | same shape: `a = (90 + L²/22) × (1 + U(−0.1, 0.1))`, `max(a, 200 × U(0.9, 1.1))` | asm |
| 51 | — | none | **null**: no handler | dec |
| 52 | `0x021d99c8` | 535 Dark Breath, 537 | same shape: `a = (100 + L²/23) × (1 + U(−0.1, 0.1))`, `max(a, 170 × U(0.9, 1.1))` | asm |
| 53 | — | none | **null**: no handler | dec |
| 54 | `0x021d9ad8` | 545 | `(10 + 2L) × (1 + U(−0.1, 0.1))`; `B` ignored | dec |
| 55 | `0x021d9b8c` | 552, 553 Break Down, 565 Blinder, 588 Thin Air | `a = (53 + 3L) × U(0.9, 1.1)`, amount `max(a, 140 × U(0.9, 1.1))`; `B` ignored | asm |
| 56 | `0x021d9c7c` | 554 Starfall | `a = (50 + 5L) × U(0.9, 1.1)`, amount `max(a, 200 × U(0.9, 1.1))`; `B` ignored | asm |
| 57 | `0x021d9d6c` | 555, 556 Wrath of the Gods | `B / 2 + 37` (signed halving toward 0) | asm |
| 58 | `0x021d9d80` | 578 Kafrizzle | `a = 7L × U(0.95, 1.05)`, amount `max(a, 280 × U(0.95, 1.05))`; `B` ignored | asm |
| 59 | `0x021d9e60` | 579 Kaboomle | `a = (100 + L²/23) × (1 + U(−0.05, 0.05))`, amount `max(a, 217 × U(0.9, 1.1))`; `B` ignored | asm |
| 60 | `0x021d9f70` | 580 Kacrackle | `a = (150 + L²/26) × (1 + U(−0.1, 0.1))`, amount `max(a, 200 × U(0.95, 1.05))`; `B` ignored | asm |
| 61 | `0x021da080` | 581 Kaswooshle | `a = L × 6 × U(0.6, 1.1)`, amount `max(a, 180 × U(0.7, 1.3))`; `B` ignored | asm |
| 62 | `0x021da168` | 582 Kazammle | `a = 7L × U(0.9, 1.1)`, amount `max(a, 260 × U(0.9, 1.1))`; `B` ignored | asm |
| 63 | `0x021da248` | 583 Magic Burst | `a = 6L × U(0.9, 1.0)`, amount `max(a, 160 × U(0.9, 1.1))`; `B` ignored | asm |
| 64 | `0x021da328` | none | **no action.** `max(35 × U(0.85, 1.15), 2L × U(0.85, 1.15))`; `B` ignored | asm |
| 65 | `0x021da404` | 201 Wolf Whistle | party actor only: `B / 2 + trunc(0.25 × S)`, `S` = word `+0x04` bits 0–9 of the member object (deftness by `party.md`'s field order, **[inferred]**); a monster actor: `B` | asm |
| 66 | `0x021da47c` | 517 Quadraslash | party actor only: the sum of the live attacks (`+0x08`) of the present party members × `U(0.95, 1.5)`; a monster actor: `B`; `B` ignored | asm |

Slot 0 and ids 46, 51 and 53 are **null** (570 actions carry 0): the amount passes through
unchanged.

**What the table shows.** The 63 live handlers fall in three classes. (a) 34 work on `B` alone:
a flat multiplier, `B × U`, `B / 2 + 37`, `B × 4 / (n + 1)`, or a family, status or metal test
(ids 1–3, 6, 7, 9–28, 30–34, 36–38, 57; 14, 31 and 37 are the identity, the same code as a null
slot, so either something else reads those ids by number or they are leftovers). (b) 18 ignore `B`
and compute from the actor's level (ids 29, 41–43, 47, 49–50, 52, 54–56, 58–64); 49–50, 52, 55–56
and 58–64 take the **larger** of the level formula and a flat number, so a low-level caster still
deals the floor. (c) 11 read the combatants' records (HP, MP, attack, a party member's stat):
ids 4, 5, 8, 35, 39, 40, 44, 45, 48, 65 and 66. Two write state outside the amount: id 35
writes `[battle + 0x8e38]` (a hit on the actor taken at `ov_024::021e57e0`, `ov_024.c:8997`) and
id 44 writes `[battle + 0x8e94]` (the flag the HP-application routine `ov_024::021de9dc` reads at
`ov_024.c:4410`, where it applies `HP − 1` when `func_ov024_021ea78c` agrees, and
`CalculateFinalDamage` at `ov_024.c:10132`); what 44's `0xFFFF` and `HP − 1` mean for the action
is **[unknown]** (probably a survive-at-1-HP outcome). `[battle + 0x8e54]`, read by id 8, is the
actor's MP stored at `ov_024.c:13466` by `ResolveAction` before the targets.

**Cross-checks.** `encyclopedia-audit.md` A5 (Falcon Slash ×0.75, Multifists ×0.5, Dragon Slash
×1.5) agrees with ids 9, 11 and 1, except that the ×1.5 is **conditional** on a family-2 target
(amended there); B14 (Metal Slash and Metalicker, `1 + random(2)` on a metal body) is the
`CalculateFinalDamage` rule above, and id 2's `B + 1` on the same target comes first. Magic Burst
exists twice: action 28 (id 8, `MP × 1.5`, spends all MP: its record's MP byte is 255) and action
583 (id 63, a level formula).

**Not established here.** The names of the families; what the actor's `+0x18` bit 9 is (id 8); the
outcome of id 44's `0xFFFF` flag; which code, if any, reads ids 14, 31 and 37 by number; the
purpose of the mirror table at `0x021ffda4`; the exact `n` (id 34); the live record's `+0x04` and
`+0x06` as maximum HP and MP, and `S` of id 65 as deftness (inferred, not run).

**Evidence** (`build/evidence/j5-damage-handlers/`, local): `table.txt` (`a509463827dc`: the 67
entries, pointers, function starts, action counts), `actions.txt` (`5cd3e8a930b1`: every id's
actions with kind, rider and MP), `handlers.asm` (`1a6f0e7f3e00`: the 63 bodies, literal pools
resolved), `handlers-decomp.txt` (`1b8efb0ebbf6`), `mirror.txt` (`19c38c93082d`), `reread.py`
(`e7d6632454c6`: regenerates all of them; needs `capstone`, the extracted overlay and the
decompilation corpus).

**Symbols.** None proposed (`re/symbols.txt` is not this batch's, and `DispatchDamageHandler` is
already named there): no handler has a name beyond its id, and a `DamageHandler_NN` would only
restate it. The 63 starts are `ov_024::021d8a40` … `ov_024::021da47c`, listed in `table.txt`.

## The transition's phases (batch `v4-battle-presentation`, read)

The swirl task's states and the delay, re-read on the European ROM to turn the measured frames
of [`battle-transition.md`](battle-transition.md) into explicit ticks (`battle/entry.rs`):

- `SwirlTask_Init` (`ov_017::021b621c`) writes `+0xfd` = 15 and `+0xfd` stays 0 when native 547
  creates the task with an object; `SwirlTask_Update` (`ov_017::021b6290`) **state 0** zeroes it
  when the battle number `+0xfe` is below 1 (a roamer's contact: `+0xfe` = `-1`), **state 2**
  starts the battle track and the swirl only once the delay is spent. The task is updated once
  per two frames (`GetTickCount` returns 2: the game's 30 Hz loop), so 15 updates = **30 fixed
  steps**; the delay therefore belongs to a set battle (`Request::Battle`, number ≥ 1) and no
  roamer, and it runs while the chr loads (state 1), so it is a wait, not a black.
- **state 2** starts the swirl when the main brightness is not already full black
  (`GetBrightness` 0 is `-0x10`), else it calls `SetMainBrightness(-16, 0)` and
  `SetSubBrightness(-16, 15)` and goes to **state 4** (the camera restore); **state 3** runs
  `SwirlEffect_Update` (`0x0204701c`) each update; **state 4** waits
  `IsBrightnessTransitionActive` and then restores the camera and ends the task.
- The **12-frame freeze** and the two load blacks are measured, not read: the freeze is the
  battle task's blocking zone load (`ov_017::021b790c` state 0 runs `func_02015438` in a loop
  while the zone's lock is held) **[hypothesis]**; the blacks are the stage's and the field's
  load times. The port spends them as ticks (`battle/entry.rs`: 12, 94, 95) because on the
  original the picture does not move during them. The scene's fade-in is the one count that is
  not exact: the brightness log changes over frames 149-161 (~13 frames, 7 levels at the 30 Hz
  pairing) while the port spends `SCENE_FADE_STEPS` = 15 fixed steps; the brightness call's
  count (`0x021d9d18`, not a function in the corpus) was not read.

## The row formation (`ov_000::02167dd8`/`02167e6c`, read)

Batch `v4-battle-presentation`. The battle's set-up (`ov_000::02164d74`) computes both sets of
places and then applies the grid: `ov_000::021675a0` (party row), `ov_000::021677fc` (monster
row), `ov_000::02167cd4` (grid places from the slot table at `iRam02167dd0`), and
`ov_000::02167dd8` writes the low two bits of `+0x5951` to 2. `ov_000::02167e6c` writes them to
1 (the row) and re-applies each combatant's row place. The port's `Formation::Row` is that
layout; the tables, read on the EU ROM (`build/evidence/v4-battle-presentation/row-tables.txt`):

| data | address (EU) | fact |
|---|---|---|
| party row turns | `0x02183158` (reached through `iRam0216769c` = `0x02183158`), 16 bytes per party size | one hero `0x323d`; two `0x335c`, `0x311e`; three `0x3570`, `0x323d`, `0x2f0a`; four `0x3570`, `0x335c`, `0x311e`, `0x2f0a` (fx12 radians) |
| party row place | `0x021830e4` (y `0xcc`, z `0x2800`), `0x021830b4` (rotation, y `0x3244`) | y 0.05, z +2.5; the heading is the table's, not a π plus a turn |
| row gap | `ov_000::02167b5c`, literals `0x02167bac` = `0x199`, `0x02167bb0` = `0xb33` | gap = clamp((0x4000 + (n−1)·0x199 − total)/(n−1), 0x199, 0xb33) |
| narrowing | `ov_000::021681f8`, literals `0x02168228` = `0x155`, `0x0216822c` = `0xb33` | kinds `0xbd`, `0xbe`, `0xbf`, `0x110` and `0x155` get `0xb33`/0x1000 = 0.7 of their width, and only when more than one monster fights; every other kind keeps `0x1000` |
| widths | `ov_000::021677fc` | each width is `(radius · factor + 0x800) >> 12` (rounded fx12); the x walk adds half a width, places, then adds the other half plus the gap; the row is centred on `-(total + gap·(n−1))/2` |

Facts: `func_ov000_021675a0` walks the party **from +x down** (`iVar3` starts at
`(count−1)·0x1800/2` and loses `0x1800` per member) while it reads the turn table forward, so
member 0 (the hero) is the **+x** end and takes the row's first turn; with heading 0 facing +z,
`0x3570` (π + 0x333/4096) at the +x end faces back toward the middle and `0x2f0a` (π − 0x333) at
the −x end likewise: **both ends turn inward** (pinned by
`battle::tests::the_row_party_turns_by_the_roms_table`, which reads the headings' sine against
the pairing). The one-hero turn is `0x323d`/4096 = 3.13989 rad,
0.0017 rad below a float π (the ROM's own approximation: `0x021830b4`'s rotation y is `0x3244` =
12868, so the table's π is its own).
The ends of a four-hero row are `0x333`/4096 = 0.19995 rad from its middle, hence the "±0.2".
The gap's target is 4.0 + one minimum gap per interval, which the old **[hypothesis]** had right;
what it lacked was the five-kind narrowing and the integer fx12 rounding (a width of 1.0 becomes
2867/4096 with the narrow factor, half of it 1433/4096: the row is asymmetric by 1/4096 per
member, as the original's).

**[unknown]**: which scripts call `ov_000::02167e6c` (none in the corpus's `calls.txt`); whether a
call for backup switches the flag to the row (`ov_025::021d8c30` recomputes the row's places
through `0x021677fc` when a monster joins, but the flag write was not found); the reinforcement
table at `+0x81b1` that `0x021677fc` reads before the placement (it builds the monster list from
the `.bact` groups); and `func_ov000_0215fc60`, which forces a one-member party row. The port's
monster row has no eight-monster cap (`0x021677fc` walks eight slots): the ROM's records ask at
most eight, so a ninth is unmodelled.

## Open points

- **[hypothesis]** the two draws BattleEmulator spends before every action are `func_ov000_0215fbe0`
  (`NextRandomBetween(3, 4)` then `NextRandomBetween(6, 8)`, drawn on **every** call whatever the hit
  code), which `ResolveAction`'s head calls once target settling is done (`func_ov000_0215440c` for a
  monster, `func_ov000_021540fc` for a party member). The call is read in the European decompilation;
  that these are the oracle's two is not checked (the oracle models no targeting). The kernel still
  starts after them; `Battle` draws them.
- **[unknown]** what follows the wake roll in the original: the monster's provocation draws
  (`func_ov024_021eb08c`: `NextRandomMax(100)` per opposing combatant when the action's `+0x1C`
  bits 19–31 is 5 or `0xc`, or its `+0x0A` bit 0 is set — the kinds our actions carry there are
  unread), `func_ov000_0215b5a0`'s hit rise, the tail of `ResolveAction`
  (`0x021ed48c`–`0x021ed564`: the tension spend is modelled, its drawing neighbours are not).
  `ActionOutcome::generator_state` is exact up to the
  wake roll and the kind-15 rise's draws of the final target, not beyond; the oracle's
  `special charge` and `rage` draws are the oracle's modelling of those and are not compared.
- **[hypothesis]** the group spells' per-target draws (die, accuracy, amount per target, one
  critical for the action): from the wiki's reading and unit tests; BattleEmulator is one-on-one
  and cannot check it.
- **[unknown]** `GetAttackBaseDamage`'s blow multiplier (`Amount::Blow::multiplier`, 1.0 for the
  plain Attack): which field of the action holds it.
- **[unknown]** the accuracy roll's remaining statuses and traits (the party trait's die of 4).
  The metal-body early miss is modelled now ("The metal body"); what `+0x18` bits `0x800` and
  `0x40` mean — the two other early misses of `RollAccuracy`, which no chapter-2 fight sets — is
  not: `func_02089174` sets `0x800` with a counter at `+0x7c`, and who calls it is not read.
  Dazzle's die of 8 and a monster's scaling accuracy are modelled.
- **[hypothesis]** Defend's absence of a turn record and of draws: the stance is taken up as the
  round begins (the wiki's reading of the command), but the command code was not read.
- **[hypothesis]** a call for backup's new HP is drawn from the world's generator by
  `func_02089630`; the call into it was not read, only the handler's `func_0x02161380`.
- **fact**: the wear-off second count starts at 4 for attack, defence, agility and dazzle. It is
  `func_ov000_021599f4`'s pair table `0x02182efc`, whose entries at offsets `+0x12` to `+0x15`
  read `(0x12, 4)`, `(0x13, 4)`, `(0x14, 4)`, `(0x15, 4)`
  (`build/evidence/v4-attack-buff/attack-buff.txt`); the `mov r1, #4` literal is the function's
  first, three-status loop.
- **[hypothesis]** a scaling accuracy's critical does not land outright: `RollAccuracy` returns 1
  before the multiplier when the target's resistance is above 0 and the cast was a critical
  (`0x02156a90`'s neighbourhood), which the model does not carry (a Dazzle critical would land
  where the model still rolls).
- **[hypothesis]** the medicinal herb's handler uses "below half its HP"; Ghidra loses the
  comparison's direction (`_fgeq`), and the wounded-ally reading is the only sensible one.
- **[hypothesis]** the combo counter's stepping (`Battle::step_combo`) is the wiki's reading of
  `func_ov024_021ea584` and `func_ov000_0215cd80`: not checked against the code here.

## Symbols

The names this note establishes (decompilation names or the wiki's proposals, EU addresses) are
in `re/symbols.txt`, section "Battle kernel and flow". `0x02032380` is `RandBelow` there
(`(int)(n × (rand() − 1) / RAND_MAX)`, decompiled), the same function `docs/re/encounter.md`
uses. `ov_024::021e7bc0 GetAttackBaseDamage` and the `NextRandom*`/`CalculateCritRate`/
`CalculatePhysicalDamage`/`RoundUp` functions are already named by the decompilation.

### Symbols this batch proposes (for `re/symbols.txt`, which is not this batch's)

| address (EU) | name |
|---|---|
| `ov_024::021da670` | `KindNothing` (kind 0; removes a combatant for `0xE1`/`0x395`) |
| `ov_024::021db7c0` | `KindDefence` |
| `ov_024::021db994` | `KindAgility` |
| `ov_024::021dc2a0` | `KindCallForBackup` |
| `ov_024::021dd534` | `KindDazzle` |
| `ov_024::021e0bf4` | `KindMpDamage` (kind 57) |
| `ov_024::021eee68` | `TargetHandlerBuff` (18) |
| `ov_024::021ef7b8` | `TargetHandlerAccelerate` (26) |
| `ov_024::021f1198` | `TargetHandlerDazzle` (54) |
| `ov_024::021f1c64` | `TargetHandlerHerb` (66) |
| `ov_024::021f45c8` | `TargetHandlerCallForBackup` (116) |
| `ov_024::021f4768` | `TargetHandlerWeirdDance` (117) |
| `ov_024::021ed890` | `PickTargetEven` |
| `ov_024::021ed8c0` | `PickTargetsByHitCode` |
| `ov_024::021db358` | `HpShare` |
| `ov_024::021df6ec` | `IsDazzled` |
| `ov_024::021e57c0` | `SetGuardLevel` |
| `0x020878b4` | `SetDefenceLevel` |
| `0x020879a8` | `SetAgilityLevel` |
| `0x02088854` | `SetDazzle` |
| `0x02087860` / `0x02087954` | `CanMoveDefenceLevel` / `CanMoveAgilityLevel` |
| `0x02088840` | `IsStanding` |

## `port:` markers

Fully translated and cited: `NextRandom`, `NextRandomMax`, `NextRandomFloat01`,
`NextRandomFloatBetween` (`battle/random.rs`), `RoundUp`, `CalculatePhysicalDamage`,
`CalculateCritRate` (`battle/damage.rs`), `GetTensionMultiplier` and `CalculateTensionBonus`
(`battle/resolve.rs`, the tension helpers). Not marked: `ResolveAction`, `CalculateFinalDamage`,
`GetAttackBaseDamage`, `InitMonsterBattleStatus` and the rolls (still partial: no
riders, no damage handler).

The battle's flow (`setup`, `round`, `ai`, `end`) marks nothing either: `ProcessCombatTurn`,
the way rules, the targeting handlers, `TryPartyFlee` and the victory routine are translated for a
battle with the chapter 2 statuses and tension (whose rise is the kind-15 handler, `0x021dc93c`,
modelled for the level and the die but not for its messages), no co-op action and no grotto, so
none is fully reimplemented.
