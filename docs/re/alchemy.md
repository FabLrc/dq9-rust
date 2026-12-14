# Alchemy: the Krak Pot, `recipe.gp2` and the `Alchemy` save block

Implementation: `crates/dq9-formats/src/alchemy.rs` (`RecipeTable`, `Recipe`),
`crates/dq9-formats/src/save.rs` (`Slot::alchemy_entry`, `SlotMut::set_alchemy_entries`),
`crates/dq9-core/src/alchemy.rs` (`Alchemy`, `success_chance`, `craft`),
`crates/dq9-core/src/state.rs` (`GameState::alchemy`), and
`crates/dq9-app/src/app/services/alchemy.rs` (the screen). Evidence lives under
`build/evidence/j7-alchemy/`. The wiki's *Alchemy* and *Alchemy-Recipes* pages agree with
the table on the cartridge; the code addresses below are overlay 6's own (identical between
the USA and European images) and the ARM9 ones the European addresses (`re/functions.txt`).

## The recipe file

`data/bin/recipe.gp2` has five members `recipe_<lg>.bin`, all 41,392 bytes and identical
because the file has no text. It is a Level-5 record table ([`table.md`](table.md)): one
`0x66` record holding `0x1d6` (470) and 470 `0x67` records of twenty integers; recipe number
**359 is absent**. Overlay 6 names the archive at `0x02160297` (`data/bin/recipe.gp2`) and
the member at `0x021602ab` (`recipe_<LG>.bin`); `ov_006::0215a5fc` queues and parses them at
stage `4`/`5` (`func_02071be8`/`func_02071c00`, EU `0x02071bf8`/`0x02071c10`).

`func_02071874` (EU `0x02071884`) converts each `0x67` record into overlay 6's 32-byte
internal record (`func_02071cc8` appends it; `func_02071d60`, EU `0x02071d70`, looks one up
by its first halfword). The twenty fields map as follows:

| value | internal offset | meaning on the European ROM |
|---:|---|---|
| 0 | `+0x00` `u16` | recipe number, 1–471, the lookup key |
| 1 | `+0x02` `u16` | result item id (`s16` at `+0x18` of its `itemdt` record) |
| 2, 3 | `+0x04`, `+0x0a` bits 0–3 | ingredient 1 id and count (1–3) |
| 4, 5 | `+0x06`, `+0x0a` bits 4–7 | ingredient 2 id and count (0 when absent) |
| 6, 7 | `+0x08`, `+0x0a` bits 8–11 | ingredient 3 id and count (0 when absent) |
| 8 | `+0x0a` bits 12–15 | chance-scaling stat selector: 0 on 448, 1–7 on the 22 alchemiracles |
| 9 | `+0x0c` bits 0–9 | minimum success per cent (100 on ordinary recipes, 10/20 on the 22) |
| 10 | `+0x0c` bits 10–19 | maximum success per cent (100 on ordinary, 40/50 on the 22) |
| 11 | `+0x10` bits 0–9 | stat value reaching the minimum (0 or 300) |
| 12 | `+0x10` bits 10–19 | stat value reaching the maximum (0, 700 or 999) |
| 13 | `+0x10` bit 20 | copied to the record; 0 on 131 recipes and 1 on 339; not interpreted here |
| 14 | `+0x0c` bits 20–27 | result item category — the Alchenomicon's grouping (EU) |
| 15 | `+0x10` bits 23–30 | result item subtype (EU) |
| 16 | `+0x14` `s16` | better recipe an alchemiracle reaches, `-1` when none (22 recipes) |
| 17 | `+0x16` `s16` | fallback / superior-only recipe, `-1` when none (22 recipes) |
| 18 | `+0x18` `u16` | By Type display rank |
| 19 | `+0x1a` `u16` | By Name display rank |

The 22 `field16` and 22 `field17` records pair both ways with the same ingredients: recipe 17
(supernova sword) names 18 at `field16` and has `field17 = -1`; recipe 18 (hypernova sword)
has `field16 = -1`, names 17 at `field17`, carries stat selector 1 and the chance range
10–40 % between stat 300 and 999. `func_0207218c` (the book's sort helper) and
`func_0207200c` skip any record whose `field17` is positive, so the book lists **448**
recipes; the alchenomicon completion denominator in [`records.md`](records.md) is 448. The
reader rejects a table whose declared count differs from its `0x67` records, a repeated or
out-of-range number, disagreeing item/count pairs, inconsistent chance/stat ranges, or a
link to an absent recipe.

## The save block (`Alchemy`, slot+15016, 948 bytes)

`GameState+0x7ac0` is copied directly by the save (`Save_UnpackMain`/`Save_Serialize`):

| offset | size | content |
|---:|---:|---|
| `+0x00` | 4 | times alchemy was performed (`func_020ac08c`/`020ac0b4`) |
| `+0x04` | 471 × 2 = 942 | recipe entries (`GameState+0x7ac4`; `func_020ac0dc` clears exactly 942 bytes, `uRam020ac240` = 471) |
| `+0x3b2` | 2 | padding, preserved byte for byte |

An entry is a `u16` scanned in slot order by `func_020ac104`/`func_020ac2d4`/`020ac234`:
bits 2–15 are the recipe number (mask `0xfffc`), **bit 0 is "discovered"**, **bit 1 is
"made"** as stored. Those entry helpers swap the two flags on reading/writing their 4-byte
`{s16 id, u16 flags}` view (`020ac104`): `020ac2d4` returns logical bit 0 = stored bit 1,
bit 1 = stored bit 0. `ov_006::02153cbc` marks the produced recipe with `3` (both), the
other recipe of an alchemiracle with `2` (discovered only, when the better recipe came out).
`func_020a0434` increments the records field `+0x10` bits 23–31 ("alchenomicon entries
found", cap 500) when logical bit 0 newly becomes set; `ov_006::02154138` then recomputes it
after an alchemiracle as the number of listed recipes marked made (entries with the made
bit whose `field17` is absent), and the performed counter is incremented and held at
`uRam02153e50` = 99,999 (`ov_006::02153cbc`).

## Chance and the alchemiracle roll

`ov_006::02153f24` reads the recipe's stat selector (`+0x0a >> 12`) and,
when non-zero, the protagonist's live stat:

| selector | stat (live member object order) |
|---:|---|
| 1–7 | strength, resilience, agility, deftness, charm, magical mending, magical might |
| 8, 9 | maximum HP, maximum MP (`member+0x134 → +0x30/+0x32`) |

With `lo = field9`, `hi = field10`, `slo = field11`, `shi = field12` and `s` the stat:

```
chance = trunc((s - slo) * (hi - lo) / (shi - slo)) + lo    in f32
clamp to [0, 100], then to [lo, hi]
```

A selector of 0 returns 100 without interpolation. The 22 alchemiracles are the only
recipes with a non-zero selector.

When the selected recipe has `field16` (a better recipe), `ov_006::0215cc70` stage 5 computes
the chance from **the better recipe's own record** (`02153f24` on `record+0x14`), draws
`NextRandomMax(GetBTRandom(), 10000)`, divides by 100 and treats `draw < chance` as success.
On success the result is the better recipe's result and the progress marks the better recipe
made+discovered and the selected recipe discovered only; on failure the selected recipe's
result comes out and the selected recipe is marked made+discovered. An ordinary recipe has
selector 0 / chance 100 and no better link: it draws nothing and always succeeds. The
alchemiracle is deterministic from the world `Random` seed (`dq9_core::alchemy::craft`).

## Craft, stock and refusals

Overlay 6 builds the ingredient stock in `ov_006::02158de0`: the bag's 152 slots and the
party members' eight held items (`member+0x454`) go into its ninth list; the party's eight
item-category arrays (`party+0x1d4`, sizes 272/48/144/192/80/96/112/64) fill lists 0–7.
`ov_006::02153a78` checks each ingredient's count times the quantity against that stock;
`ov_006::021537d0` also records the bag slot indices. `ov_006::021599c0` keeps the craft
quantity in 1–9 and switches prompt 8 ("Ready to pop those in…") when two cannot be made,
prompt 6 ("How many shall I cook up?") otherwise. On confirmation `ov_006::02153cbc`
records the progress and increments the counter, then `ov_006::0215759c` gives the result
(quantity copies, `Items_Give`, `0x0207d310`) and consumes each ingredient count per dish
with `Party_TakeItem` (`0x02086d98`: bag, the two category bags, then held items).
`str_ren` 2 is the lacking-ingredients refusal, 11 the no-match line, 6 "How many shall I
cook up?" and 10 "Ready to pop those in and let me get bubbling, then, are you?".

The port's `dq9_core::alchemy::craft` keeps the same order (validate recipe, check every
needed ingredient in bag + held items, check the bag can take the result without clamping,
roll, consume bag then held items, add result, record progress, increment the counter). It
refuses explicitly with `UnknownRecipe`, `MissingIngredients`, `BagFull` or
`InvalidQuantity`, and every refusal is side-effect free: the original's `Items_Give` has no
full-bag preflight before `0215759c`'s consumption, so the port preflights the bag to keep
the refusal invariant rather than losing ingredients or a clamped stack.

**Try Your Luck** is `func_02071da4` (EU `0x02071db4`): it scans the recipes for the same
number of present ingredient slots as chosen items, requires each chosen count to be a
whole multiple of the recipe's count, requires every quotient to be the same positive
multiplier, and returns that recipe and multiplier. `RecipeTable::match_ingredients`
reproduces the match; the port's screen does not yet show the pot's free-ingredient flow.

## The talk tag and the screen

The Krak Pot is a facility opened by the bare `<RENKIN>` tag (code 7 of `func_0206f550`'s
table, `ov_017` service dispatcher), both on its own line and after `<END>`; `service_tag`
now recognises it (`crates/dq9-app/src/talk.rs`). `crates/dq9-app/src/app/services/alchemy.rs`
loads `recipe_en.bin` once and lists the 448 recipes sorted by `rank_name` (By Name), with a
`[made]` suffix for a recipe whose made flag is set. Confirm opens the detail: the result
line, each ingredient as `need x name (have n)` (enabled when the party holds enough), the
quantity changed by Left/Right in 1–9, and Confirm calls `dq9_core::alchemy::craft`. A craft
updates the live `Alchemy` entries and `Records` (`alchemy_performed`,
`alchenomicon_found`); the application takes them back through `Services::take_progress`
and `App::save_state` writes them into the slot (`GameState::alchemy`, `Records`), so the
`Alchemy` block round-trips with the save.

Limits: the Alchenomicon's category tabs and By Type sort (`field14`/`field15`,
`field18`), the pot's `bm_rrb` labels and `str_ren` dialogue lines, the pot animation and
the free Try Your Luck screen are not drawn; the screen uses port words. The first word of
`field13` is unestablished. The exact refusal wording is the port's own (from the core
error); the original's message sequence is reduced to a footer line. Recipe books' world
locations are not mapped (`docs/re/facility.md`).
