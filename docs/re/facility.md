# Facilities: inn, church, shop, bank and treasure

Implementation: `crates/dq9-formats/src/facility/` (`shop.rs`, `inn_church.rs`, `bank.rs`, `treasure.rs`)
and `crates/dq9-core/src/facility/` (`inn.rs`, `church.rs`, `shop.rs`, `bank.rs`, `treasure.rs`); real-ROM
tests `crates/dq9-formats/tests/facility_rom.rs` and `crates/dq9-core/tests/facility_rom.rs`.
The data are read from `data/bin/menu/shopdata1.bin`, `data/prm/itemdt_*.gp2`,
`data/scenario/str_in<k>.gp2`, `data/scenario/str_ch<k>.gp2`, `data/bin/menu/str_bank.gp2` and
`data/scenario/treasure.nsarc`; the rules cite the game's code.

Everything below was checked on the European release (`YDQP`). The wiki pages read are
*Items* (shops, the two prices), *Inns-and-Churches*, *Time-Of-Day*, *The Quester's Rest*,
*Treasure*, *Getting-Around* (§ locked chests) and *Text events*. Wiki addresses are the USA
release's unless the page marks them **EU only**, as this one does; the code was re-read
through the [dqix-decomp](https://github.com/DQIX/dqix-decomp).

## How a talk line opens a facility

`func_0206f550` strips a service tag off a talk line and `func_0206f6cc` switches on the code
it leaves (wiki *Text events*): `<INN=n>` and `<CHURCH=n>` open the files `str_in<n − 1>` and
`str_ch<n − 1>`, `<SHOP=n>` the shop numbered *n*, `<BANK>` — no number — the bank
(§ "The bank" below) and `<DAMA>` — no number — Alltrades Abbey (§ "Alltrades Abbey" below).
The tag number is the shop's own number
(value 0 of its record), with no indirection.

Chapter 2's talk files are `M01B0`, `S01B0` and `D01B0` (letter B is chapter 2: `TalkTask_Update`,
`ov_017::021b8e8c`, applies `"ABCDEFGHIJSTKLMNOPQ"[chapter − 1]`). Counted over the English
files (`cargo dq9re text`, then a search for the tags):

| file | `<SHOP=32>` | `<INN=1>` | `<INN=2>` | `<CHURCH=1>` |
|---|---:|---:|---:|---:|
| `M01B0` (Angel Falls) | 3 | 8 | 6 | 6 |
| `S01B0` (Mountain Pass) | 0 | 0 | 0 | 0 |
| `D01B0` (Hexagon) | 0 | 0 | 0 | 0 |

The Mountain Pass and the Hexagon have no shop, no inn and no church. `M01A0` (chapter 1) also
carries `<INN=1>`, `<INN=2>`, `<CHURCH=1>`, `<SHOP=32>` and one `<CHURCH=3>` (the
adventure log on the village table, `str_ch2`, per the wiki); the facility a map opens
therefore depends on the chapter, not on the map alone.

`<INN=1>` and `<INN=2>` are both Ivor's (NPC 7 of the village): the first opens `str_in0`, the
second `str_in1`, and both files ask **5 a head**. `<CHURCH=1>` opens `str_ch0`; `<SHOP=32>` is
shop 32.

## Chapter 2: what the application needs

Map ids: Angel Falls `M01M01` to `M01M12` are 1100 to 1112, the Mountain Pass `S01M01` is
5101, the Hexagon `D01M01` to `D01M05` are 7101 to 7105 (`docs/re/maplist.md`).

| | Angel Falls (1100–1112) | Mountain Pass (5101) | Hexagon (7101–7105) |
|---|---|---|---|
| shop | **32**, 18 items, rate 100, kind 3 | — | — |
| inn | `<INN=1>` → `str_in0`, `<INN=2>` → `str_in1`, 5 a living head; greeting 1000/1001, menu 0/1/2, too poor 1020, resting 1010, rested 1011, leave 1090; style 0 | — | — |
| church | `<CHURCH=1>` → `str_ch0`: Confession, Divination, Resurrection, Purification, Benediction, Nothing; prices 1061, too poor 1063, done 1070; Confession 1010/1011/1012/1013/1014/1015/1016/1090, saving 100, power off 110 | — | — |
| containers | 12, all drawing: 4 cupboards, 4 barrels, 3 pots, 1 blue chest | 1 red chest (gold ring) | 9: 5 red chests, 2 blue chests, 2 pots |

The village shop's 18 items and what it asks (rate 100, so the ask word as it stands), in stock
order — the numbers the shop window prints:

| item | asks | item | asks |
|---|---:|---|---:|
| medicinal herb 22000 | 8 | leather shield 21291 | 90 |
| antidotal herb 22004 | 10 | bandana 12410 | 45 |
| chimaera wing 22019 | 25 | plain clothes 13005 | 30 |
| copper sword 20004 | 150 | wayfarer's clothes 13095 | 70 |
| soldier's sword 20005 | 240 | leather armour 13101 | 180 |
| leather whip 20300 | 95 | cotton gloves 15003 | 50 |
| feather fan 20100 | 110 | boxer shorts 16094 | 30 |
| pot lid 21296 | 40 | cotton trousers 16213 | 80 |
| | | sandals 17406 | 18 |
| | | leather shoes 17404 | 40 |

### The containers

The chapter 2 maps' records, from `treasure.nsarc` (number = the game-wide numbering, id = the
container's own). Positions are in the maps' units and omitted here; `facility_rom` checks a
few. A cupboard's record has three values and so no place of its own (its cabinet pairs it).

| map | number | id | container | contents |
|---|---:|---:|---|---|
| `M01M03` | 16, 17 | 189, 190 | cupboard, cupboard | rank 16, rank 14 (`randTTT`) |
| `M01M04` | 18, 19 | 288, 289 | pot, pot | rank 6, rank 6 |
| `M01M09` | 20 | 191 | cupboard | rank 16 |
| `M01M07` | 21 | 290 | pot | rank 2 |
| `M01M07` | 22, 23 | 3, 4 | barrel, barrel | rank 2, rank 1 |
| `M01M10` | 24 | 192 | cupboard | rank 14 |
| `M01M08` | 25 | 566 | **blue chest** | rank 1 (`randTBox`) |
| `M01M08` | 26, 27 | 5, 6 | barrel, barrel | rank 1, rank 3 |
| `S01M01` | 28 | 150 | red chest | item 18007, a gold ring |
| `D01M01` | 29 | 7 | red chest | item 21291, a leather shield |
| `D01M02` | 30 | 568 | blue chest | rank 1 |
| `D01M03` | 31 | 8 | red chest | item 20100, a feather fan |
| `D01M03` | 32 | 9 | red chest | 210 gold |
| `D01M04` | 33 | 569 | blue chest | rank 2 |
| `D01M05` | 34, 35 | 10, 161 | red chest, red chest | item 22048 (a seed of deftness), item 13102 (a scale armour) |
| `D01M05` | 36, 37 | 564, 565 | pot, pot | rank 7, rank 5 |

No chapter 2 chest is locked. The chapter 2 red chests' flags are therefore
`0x212 + id`: 0x2a8 (150), 0x219 (7), 0x21a (8), 0x21b (9), 0x21c (10), 0x2b3 (161).

## Shops — `data/bin/menu/shopdata1.bin`

A tagged data table: the date strings, a `0x66` record holding 37, and 37 `0x67` records of
22 integers (wiki *Items*, § Shops; the reader `facility/shop.rs`). Measured over the 37:

| value | meaning | measured |
|---|---|---|
| 0 | the shop's number, what `<SHOP=n>` names | 0 to 37, **31 absent** |
| 1 | not established | 1 to 5; 3 on 11 shops, 4 on 8, 1 on 11, 2 on 6, 5 on 1 |
| 2–19 | eighteen item ids, 0 empty | 1, 6, 12 or 18 filled (18 on most) |
| 20 | a price rate in percent, **INFERRED** | 100 on 35 shops, 500 on 2 (12 and 34) |
| 21 | the kind of shop, **INFERRED** | 0 on 8, 1 on 10, 2 on 10, 3 on 6, 4 on 2, 5 on 1 |

Shop 12 (12 items) and shop 34 (6 items: the herbs, the wings, the seeds and the rings) are the
rate-500 ones. Every item any shop sells has a price above 0 in the item tables — checked over
all 330 sold ids.

### The two prices

An item record (`itemdt_<category>_<language>.nat`: a 12-byte head, then 32-byte records,
`docs/re/item.md`) carries the id as `s16` at `+0x18`, **what a shop gives** as `u16` at
`+0x1a` and **what it asks** at `+0x1c`, a price or a code on the given price (the wiki
numbers these `+0x06` and `+0x08` from a record starting four bytes earlier):

| ask word | what a shop asks | the village's |
|---|---|---|
| `0xFFFF` | twice the given price | 11 of its 18 |
| `0xFFFE` | twice, and one | 2 |
| `0xFFFD` | twice, less one | 1 |
| `0xFFFC` | ten times | 4 |
| any other | the number itself | — |
| 0 | no shop sells the item | — |

Checked: the medicinal herb gives 4 and asks 8; the chimaera wing gives 12 and asks 25; the
leather whip gives 48 and asks 95; the copper sword gives 15 and asks 150 — the four codes,
with the prices of the wiki's let's play and the Signature Series guide. A shop's rate
multiplies what it asks (**[hypothesis]**: the wiki leaves open whether it also touches what
a shop gives, which this model does not).

**Rules** (`dq9_core::facility::shop`): a stack holds 99 copies (`func_0207c378`) and the bag
152 slots; buying takes the gold and fills one stack, and refuses a quantity past 99, a price
past the gold, or a stack that will not fit the bag — **[unknown]** whether the game offers a
partial purchase instead. A sale gives what a shop gives for each copy (the given word) and
takes the copies from the bag (`Bag_Remove`, `0x020a0a18`, behind `Bag::remove`), the gold held
to 9,999,999.

### Stornway's weapon shop (shop 0)

The first shop beyond Angel Falls is Stornway's weapon shop, **shop 0**, in map `C01M04`
(id **104**, `docs/re/maplist.md`). The demo save (`build/sav/demo.sav`, C01M09, chapter 19
step 2 substep 1, 38,754 gold) stands in the town's church; its area word set to 104 puts the
party at `C01M04`'s start record, and the room and its counters are the cartridge's
(melonDS, `build/evidence/shop-ds-oracle/run/35-day-front.png`).

The line is `C01Q0` (chapter letter Q) `024_en.bin` record 3, "Welcome to the weapon shop.
How can I help you?" `<ADD><SHOP=0>`, of **NPC 24** (`n003a`, zone 80, day position
`(−4.33; 0.18; −0.51)`). NPC 51's `051_en.bin` record 2 carries the same tag at night, and
NPC 136's `136_en.bin` record 1 opens **shop 37** instead, the son's counter: shop 37 is
another record (12 end-game weapons), not this one. The talk zone of the day placement is
`x −3.94..−2.84, z −0.20..1.00` (record 6 of `C01place.bin`); from there
`cargo dq9re talk data/scenario/C01Q0.gp2 024_en.bin --step 2 --substep 1 --zone 80` chooses
record 3. At night NPC 24 moves to the back room `(−1.36; 0.13; −8.62)` (the horse story) and
**NPC 51** (`n004a`) takes the counter at the same `(−4.33; 0.18; −0.51)`, zone 80; its
`051_en.bin` record 2 also chooses `<SHOP=0>` (`cargo dq9re talk … 51_en.bin --night --zone 80`),
so the shop opens by day and by night.

The record, read from `shopdata1.bin`: class 3, **rate 100**, **kind 0**, the 18 weapons in
stock order — the order the window prints and the order of `shop_rows` in the application.
Asks are the records' ask words (`0xFFFC` ten times, `0xFFFF` twice, `0xFFFD` twice less one,
a literal on the bamboo lance), gives the given words:

The rows, in stock order:

| # | item | id | gives | asks |
|---:|---|---|---:|---:|
| 0 | copper sword | 20004 | 15 | 150 (`0xFFFC`) |
| 1 | soldier's sword | 20005 | 120 | 240 (`0xFFFF`) |
| 2 | Rapier | 20003 | 240 | 480 (`0xFFFF`) |
| 3 | bamboo lance | 20500 | 8 | 85 (literal) |
| 4 | iron lance | 20503 | 225 | 450 (`0xFFFF`) |
| 5 | paring knife | 19050 | 7 | 70 (`0xFFFC`) |
| 6 | bronze knife | 19051 | 100 | 200 (`0xFFFF`) |
| 7 | divine dagger | 19052 | 320 | 640 (`0xFFFF`) |
| 8 | oak staff | 20403 | 12 | 120 (`0xFFFC`) |
| 9 | wizard's staff | 20494 | 420 | 840 (`0xFFFF`) |
| 10 | leather whip | 20300 | 48 | 95 (`0xFFFD`) |
| 11 | thorn whip | 20301 | 175 | 350 (`0xFFFF`) |
| 12 | laundry pole | 20600 | 4 | 40 (`0xFFFC`) |
| 13 | carrying pole | 20601 | 265 | 530 (`0xFFFF`) |
| 14 | stone claws | 20800 | 50 | 100 (`0xFFFF`) |
| 15 | iron claws | 20801 | 310 | 620 (`0xFFFF`) |
| 16 | feather fan | 20100 | 11 | 110 (`0xFFFC`) |
| 17 | iron fan | 20101 | 150 | 300 (`0xFFFF`) |

The names are the English item table's (`itemdt_w_en.nat`, `docs/re/item.md`); the amount
window prints the ask word at the shop's rate, i.e. the asks above. **The four codes** are the
same ones the Angel Falls items pin, and the leather whip (95) and copper sword (150) are two
of the four prices checked against the wiki's let's play. The window `shop_rows` draws in this
order is the stock order; buying the copper sword takes 150 and selling it back adds 15 (the
app test `stornoways_weapon_shop_buys_and_sells_the_copper_sword`). A full stack (99), 149
gold and a full bag each refuse it and change nothing
(`stornoways_weapon_shop_refuses_a_full_stack_poor_gold_and_a_full_bag`), and the real-ROM
test pins the record (`stornoways_weapon_shop_sells_its_weapons_at_the_records_prices`).

### The DS capture (buy and sell)

The shop was opened on the console and bought and sold from, on the demo save with two fields
written by `dq9re save --set` (the setters seal the checksums and mirror slot 1): `area=104`
and, for the day run, `day_timer=300` (the demo's own 42.649 s is night, `save.md` § "Clock
and time of day"); `build/evidence/shop-ds-oracle/day104.sav` (`065d02c2e0db`) and
`night104.sav` (`2e9c29c59a2e`). The ROM boots in the melonDS DS libretro core through
`scripts/melondsds_host.py`; keys are real presses and no game memory is written (driver:
`build/evidence/shop-ds-oracle/drive.py`).

Day (phase 2, clock 300, map 104): the party arrives at `C01M04`'s start record,
`(−1.33; 0.18; 1.97)`. The keeper NPC 24's zone `x −3.94..−2.84, z −0.20..1.00` is reachable
only in its north half: the counter's diagonal collision stops a hero walking straight west at
`(−2.805; 0.18; 0.58)`, *outside* the zone, and the action button there keeps no NPC
(`GameState+0x5724` = `0xffffffff`; `run/41-inside.png` `dec45a8b74e4`) — that is the visit
the earlier note reported as a gap. Walking north of the counter and then into it (target
`(−3.5; 0.6)`) reaches `(−2.97; 0.18; 0.81)`, inside the zone; the action button then opens
"Welcome to the weapon shop." with **Buy / Sell / Cancel** (`run/36-day-talk.png`
`a6c594b00ecd`, `run/C2-menu.png` `5f3cb5cc5385`).

The buy list prints the record's rows 0 to 5 — copper sword 150G, soldier's sword 240G,
**Rapier** 480G, bamboo lance 85G, iron lance 450G, paring knife 70G — page 1/3, "Number Held"
for the copper sword 3 (`run/38-day-next2.png` `f0542a8b21f3`). Buying one copper sword asks
"That'll be 150 gold coins" (`run/93-price.png` `597e1a17b433`); the **gold goes 38,754 →
38,604** (−150) and Number Held 3 → **4** (`run/94-bought.png` `b408da734e63`, `run/C1-list.png`
`6b9cea900a8d`; `run/buysale-day.log` `253d8a4ca7c5`: gold 38754 at frame 3236, 38604 at 5322).

Selling goes Buy/Sell/Cancel → Sell → Items → Who? → Pali → Medicinal herb; its panel reads
`Buy price 8G`, `Sell price 4G` (`run/D1-herb.png` `4edccb05892d`), the offer is "A medicinal
herb? I'll give you 4 gold coins for it" (`run/D2-qty.png` `78fdca0eb5af`), and the **gold goes
38,604 → 38,608** (+4, `run/D4-sold.png` `d048a9489df1`, gold 38608 at frame 5664 in the same
log).

Night (phase 0, clock 42.649): NPC 51 stands at the counter with zone 80; the same walk and
press open the same list (copper sword 150G, soldier's sword 240G, Rapier 480G…), i.e. shop 0
(`run/52-next.png` `e66fc1c4b304`, `run/54-next.png` `d31b07e12291`). NPC 136's counter is in
the same room: it answers "I quit the soldiering life…" and opens **shop 37** instead.

The asks and gives above are therefore the console's own: 150 for the copper sword, 4 for a
medicinal herb — the record's words as the shop prints them. **[unknown]** which bag the
purchase fills and the sale debits: the save-loaded copy in RAM (`GameState_Party+0`,
capacity 152, 101 slots used) still counts **0** of item 20004 after the purchase and 74
medicinal herbs after the sale, so the shop works on another copy (the "equipment bag" the
keeper names) whose address stays open.

## Inns — `str_in<k>.gp2`

A `.nat` file in the system-strings layout (wiki *System Strings*; the reader is
`battle::text::MessageTable`, reused by `facility/inn_church.rs`). Currently 15 files,
`str_in0` to `str_in14`, so `<INN=1>` to `<INN=15>`.

| message | |
|---|---|
| 0, 1, 2 | the menu labels: Stay Overnight, Rest, Cancel |
| 50 | the keeper window's style — 0 on 13 files, 2 on 2, 3 on the bed of `str_in14` (the wiki's INFERRED narration) |
| 1000 | the greeting by day: `<val_1>` the beds, `<val_2>` the price |
| 1001 | the greeting at night |
| 1002 | the greeting of a guest in another world's inn |
| 1010, 1011 | as the screen goes black, and after the rest |
| 1020 | too poor |
| 1090 | leaving |
| 10000 | **the price a head**, as decimal digits |

**Measured:** 5 in `str_in0` and `str_in1` (Ivor's), 4 in `str_in2` and `str_in3`, 5 to 12
elsewhere, 0 in `str_in14` (the soft bed, `<INN=15>`). The price is a head's price times the
**living** (`0x0215d0d4`–`0x0215d108`; a member with HP 0 needs no bed, `func_02061bd8`). The
Quester's Rest counter charges a flat 3 a head, a constant in code (`0x0215d0c4`), and its
words are `str_rki`, not a `str_in`; the counter's own Stay/Rest menu is not wired to this
inn model (only Patty's party management is, § "Patty's Party Planning Place").

**EU only:** in `str_in3` to `str_in13`, line 1000 prints the price as `<val_1>`, the bed count,
where its talk lines' copies say `<val_2>` — checked in all 11 files; the wiki reads it as a
slip of the service's text (**INFERRED**).

The flow (`func_ov003_0215c924`, overlay 3): greeting; the menu — **Stay, Rest, Cancel by
day; at night Stay and Cancel** (night is the night phase alone, morning and evening counting
as day); Stay or Rest pays, black, jingle 55, a hold of 180 ticks, **the living's HP and MP
full** (never the dead raised, nor poison or a curse touched), the clock to the **day's start
(210 s) for Stay** and to the **night's start (0 s) for Rest** (`GameState::SetTimeOfDay`,
`0x02010374`; wiki *Time-Of-Day*, § What sets it), then 1011; Cancel says 1090. The talk line
says Rest is "until evening", which is the text's word for it, not the clock's value.

## Churches — `str_ch<k>.gp2`

Eight files, `str_ch0` to `str_ch7`, so `<CHURCH=1>` to `<CHURCH=8>`. Labels 0 to 5 are the
menu — Confession, Divination, Resurrection, Purification, Benediction, Nothing — and **an
empty label leaves the service out**. Measured over the English files:

| file | services missing |
|---|---|
| `str_ch3` (the Observatory) | Resurrection, Purification |
| `str_ch7` | Confession (a table with no priest, the adventure log) |
| the other six | none |

The words: 10 the status window, 11 "On whom?", 12 the member's name, 13 Dead, 14 Poisoned,
15 Cursed, 20/21 Yes/No, 31 to 42 the vocation names (`30 + the vocation's number`; message 30
itself is in no European file, so the Guardian has none — **not established**), 1020 to 1023
the divination, 1030 to 1032 Resurrection, 1040 to 1042 Purification, 1050 to 1052
Benediction, 1061 the price, 1062 refused, 1063 too poor, 1070 back to the menu, 1100 a
coffin brought in, 1081/1082 waking after a stay.

### After a wipe-out — `data/scenario/chur_messet.bin`

`func_ov017_0219bfb4` (mode 2) is the map request the wipe-out makes; once the revival map is
loaded it picks **which priest speaks**. The file has 21 tagged records: three headers
(`0x65` date, `0x64` time, `0x66` count 18) and **18 `0x67` map records**, each a map then
**three spans of four strings**: the lowest and highest story major the span covers, and the
voice by day and by night. The first span that holds wins; a span whose two ends are `0` (or
empty) holds for every major, which is how the last span works as a catch-all. An empty voice
string is 1 (`0x020d3018` tests the string, `0x02005a94` is `atoi`; `Save_IsDaytime` chooses
the column). **Voice 3 says nothing**; any other voice runs overlay 3's church in mode 2
(`ov_017::021ba998`: `ov_003::02158bb8` builds it, `02159174` sets the mode, `+0x5a0` holds
the voice, `02158e94` steps it), whose state 10 (`ov_003::0215af9c`) shows
`str_ch<voice - 1>` message **1080 + mode = 1082**, and whose state 11 ends the visit. Voice 0
reaches `str_ch0` too (the task clamps `voice - 1` to 0). A map with no record uses voice 1
(the wiki's "the rest").

The European voices, read from the file:

| map | story majors | day / night voice |
|---|---|---|
| 1106, Angel Falls | 1 only | **3 (silent)** |
| 1106 | 2 to 17 | 1 |
| 216, Gleeba | 1 to 16 | 1 / 2 |
| 216 | 17 | 1 |
| 1800, Dourbridge | any | 5 |
| 2005, Batsureg | any | 6 |
| 406, Wormwood | any | 7 |
| 5700, Gortress | any | 7 |
| 4506, the Observatory | any | 4 |
| 4106 | any | 4 |
| 2205, 5801 | any | 2 |
| 109, 1202, 1307, 1506, 1903, 2104, 2309, 4201 | any | 1 |

A record's third span is the catch-all `0 0 0 0`, so major 18 and above at 1106 give voice 0,
which the task turns into `str_ch0` as well.

**No line announces the halved purse.** `func_02010604` halves it (`lsr #1`) and says nothing;
the church files' messages 1080 to 1083 are only 1081 and 1082, both prayers, so a "gold
line" does not exist on the cartridge. The application's `status` log prints the amount; the
game does not.

The prices, by the member's level in the vocation they stand in L
(`0x0215a8e0`–`0x0215a99c`):

| service | price | check |
|---|---|---|
| Resurrection | ⌊(L² + 20) / 20⌋ × 10 | 10 at L 1, 60 at 10, **460 at 30**, **4,910 at 99** |
| Purification | 5 | — |
| Benediction | 30 × L | 360 at 12 |
| Divination | free | — |

**Effects.** Resurrection fills HP and clears every status bit but the curse
(`func_02048150`), MP untouched. Purification clears the poisoned bit (its line 1041 says
poison; **[hypothesis]** that this is its whole effect). Benediction clears the cursed bit and
takes every worn item whose record's `+0x08` word has bit 18 into the bag — the exact rule,
the ten European items and the absence of a line are in "Benediction's unequipping" below.
The status word is `[member+0x130]+0`: bit 0 dead, 1 poisoned, 2 cursed;
death is the member's HP being 0, and what sets the other two is **not established**. The
caller keeps the two bits beside the party (`facility::church::MemberStatus`).

**Confession** saves the adventure log: `ov_003::02159d0c` (state 3) is the whole flow, in
§ "The Confession" below; the application runs it and writes the save (`v3-save-menu`), so the
core has no "unavailable" fallback any more.

**Divination**: free; line 1021 with the experience wanted when the next level's row is above
the member's experience, 1022 at level 99, **[hypothesis]** 1023 when the experience for the
next level is already held (the level is taken after the battle, `func_ov023_021f0a5c`).

### The Confession — `ov_003::02159d0c`

The menu's first row does not open a member list: it runs the church's own state 3, whose
lines the **same `str_ch` file** holds. Read from the European `str_ch0`
(`dq9re msg data/scenario/str_ch0.gp2 str_ch0_en.nat`, dump `build/evidence/v3-save-menu/str_ch0.txt`
`9e8411c6ede4`):

| line | words (English file) | where |
|---|---|---|
| 1010 | "Confess all that you have done before the Almighty, child. / And would you permit me to record your works in the adventure log?" | the greeting (`iRam0215a594`; `+8` = **1018** in another's world, not modelled) |
| 1012 | "You would prefer not to create a record of your adventure? Very well, if that is your decision..." | No at 1010 (`0x3f4`) |
| 1013 | "Do you intend to continue on your adventure at this point, my child?" | after 1012 and after a write (`0x3f5`, `uRam0215a5a0 + 2`) |
| 1015 | "By the Almighty! You intend to take a rest from your adventures without recording what you have done ... Are you sure this is what you want?" | No at 1013 (`uRam0215a5a4`) |
| 1016 | the words of 1010 again | No at 1015 (`0x3f8`), which asks 1010 again |
| 100 | "Saving adventure log. Do not turn the power OFF or remove the DS Game Card!" | while the slot is written |
| 1011 | "I have successfully recorded your adventure log." | after the write (`uRam0215a5a0`) |
| 1014 | "O merciful Almighty, please grant this child a peaceful respite." | the rest accepted (`uRam0215a5ac`) |
| 110 | "Bless you, my child. Please turn the power OFF." | state 9, the adventure ends (`0x6e`) |
| 1090 | "May the Almighty be with you. I hope to see you in our church again soon." | "continue" (`uRam0215a5b0`) |

**None of 1061, 1062, 1063 or 1070 belongs to it**: 1061/1062/1063 are the cure's price,
refusal and too-poor lines, and 1070 is the cure's "anything else?" back to the menu. The
Confession does **not** return to the menu: every branch ends in 1090 (back to the field) or
110 (the adventure ends).

The flow, substate `+0x580` of state 3 (`+0x588`):

1. **0**: shows 1010 and opens the answer window on **row 0, Yes**
   (`func_ov003_0215bf18(param_1, 0)`: its `param_2` is the preselected label, `func_020e29a8`
   storing it at `+0x16` for `+0x14`, the highlighted row). Row 0 is Yes because the same window
   pays a cure on `iVar5 == 0` (`func_ov003_0215a740`).
2. **Yes** (**2**): the confession trigger 0xC fires (`Trig_Fire`, `0x020649c0`; **no rule of
   event 12 exists on the European build**, see "The trigger and the jingle" below), line
   **100** is shown, **jingle 60** (`Bgm_UpdateJingle` = `func_0209c830`, `0x3c`), a 60-frame
   wait (`func_020bc0a4(0x3c)`)
   that sets `0x59c = 1` ("this visit wrote the log"), then `Save_WriteStep`
   (`func_020aad1c` USA = EU `0x020aad2c`) with mode 1 (0x15 in a link session): **the normal
   slot** is written, then the same image again at `0x8010` (the mirror, § "Role of the two
   slots" of `re/save.md`). When it completes, **1011** then **1013** (window on row 0).
3. **1013 Yes** → **1090**, the visit ends (substate 7 → state 0xb): the field resumes.
   **1013 No** → **1015** when `0x59c` is clear, and **1014 + state 9** when it is set: a log
   just recorded cannot be "restarted from your last confession", so the game does not ask the
   rest's question after a write.
4. **1015** opens on **row 1, No** (`func_ov003_0215bf18(param_1, 1)`): **Yes** → **1014**, then
   state 9; **No** → **1016** and back to state 1, whose window then asks with 1016's words.
5. **No at 1010** → **1012** + **1013** (state 4): Yes farewells with 1090, No walks into the
   1015 question (with `0x59c` clear, as no write happened).
6. **State 9** (`ov_003::0215b1dc`): the screen darkens, **1014** is shown, then **110** —
   and stays there: `0x588` is never 0xb, so the church task does not end and no title screen of
   the game's own follows. 110's words are the instruction to switch the console off.

In another's world (`func_0202b7d8` + `func_0202c540`) the greeting is 1018, the rest shows
1017 and no slot is written (`func_0x021d1118`); no link session exists in the port.

The port (`app/services.rs`, `Screen::Confession`) runs the same lines in the same order with
the file's own words, the same initial rows (Yes at 1010/1013/1016, No at 1015), the same
`0x59c` branch after a write, and X on a question answers No (`func_ov003_0215bf18` returns -2
for the cancel and every branch of state 3 reads `-2 || 1` as No); the write is `App::confess`
(`app/facility.rs`): `GameState::from_play`
over the live state with the input slot as base, `write_into`, `SlotMut::seal`,
`Save::mirror_normal_slot`, then a temporary file and a rename (`re/save.md`, § "Writing a
session"). The port decisions, documented rather than silent:

- **the destination**: `--save-out` when it is given, else the `--save` container **itself**
  (the DS writes its own cartridge's slot); with neither option — or without `--save` — there is
  no container, so the entry says why (a port line, not a ROM one) and writes nothing. The write
  updates `Save::current_slot` (the first valid normal slot), which is slot 0 for every ordinary
  container: the original writes slot 0 unconditionally.
- **the ending**: 110 is shown, then the interactive app shows the title screen
  (`App::end_session`: the original stays on 110 and is switched off; the port cannot power off
  and returns to `ov_004`'s slot check, as the next switch-on does). A headless run only sets
  `session_over` and keeps its steps; the church's own tests and the pilots are unchanged.
- **not modelled**: the 60-frame hold before the write (the write is synchronous and 100 stays
  up until a key) and the link-session variants (1018/1017); the cures' 59 is not played
  either. The Confession's trigger 0xC and jingle 60 are wired where the original fires them
  (below).

**The trigger and the jingle.** The Confession's "Yes" fires trigger event `0xC`
(`ov_003::02159d0c` substate 2: `Trig_Fire(func_0205ec34(), 0xc, words)`, `0x020649c0`). Every
registered rule comes from a `data/scenario/trigger<map>.bin`: `Trig_Register` (`0x0206440c`)
is called only by `Trig_LoadRecord` (`0x0206462c`), the file's record handler. **No rule of
event 12 exists on the European ROM**: all 76 `trigger*.bin` were read (`dq9re triggers <file>
--event 12`, evidence `build/evidence/church-trigger-jingle/trigger-event-12.txt`
`c8a501a917a2`), and every
file reports 0 — so `Trig_FindMatch` finds no chain, `Trig_Fire` returns 0 and
`Trig_RunDeferred` (`0x0206f82c`) is never entered. The trigger therefore has **no consumer**
and firing it changes nothing; the port keeps the event and its point as
`church::CONFESSION_TRIGGER` but has no rule to dispatch (`no_trigger_rule_answers_the_confession`,
core, real ROM).

Substate 100 then requests jingle **60** (`func_0209c830(uRam0215a598, 0x3c)`,
`Bgm_UpdateJingle` `0x0209c850`), after line 100 and before the 60-frame
`func_020bc0a4(0x3c)` wait and `Save_WriteStep` (`func_020aad1c`): the sequence is
`bgm.sdat` index 60 = `ME_011` (`dq9re sdat bgm seq`, evidence `bgm-sequences.txt`
`8a6ea45087c5`; the whole function, `confession-decomp.txt` `28b3ebbdd4c7`). The port
requests it at the same point (`App::confession_jingle`, `Sound::Jingle(60)` through native
720: the music fades, the jingle plays, the music resumes, `sdat.md`, § Jingle); a
muted or headless run ends the wait at once. Test
`the_confessions_yes_asks_for_the_jingle_once` (app, real ROM) pins the request at the "Yes",
once, and nothing on a page key or a No; the write and its image are unchanged.

The line is drawn in the DS's own lower-screen layout (`church-confession-screen`): the field's
message window (`talk.rs` `WINDOW`, measured on the DS at x 3–252, y 117–188) for the words, the
church's service list at x 153–246, y 15–110 with the chosen row orange, the party's status at
x 9–118, y 17–94 (a row a member: level and HP/MP bars) and the gold at x 162–246, y 1–14; the
answer window is 38×42 at x 215–252, y 73–114 over the list's right end, its cursor an orange
quad (the game font draws `>` blank). It is the one facility drawn on the field's screen, over
the 3D view (`Services::draws_over_field`), as the DS does; the other facility screens keep the
screen the field does not use. A `<PAGE>` is the message window's own page wait: a key shows the
next page and the answer window takes a key on the last page only (`ds-greeting-2.png` →
`ds-greeting-question.png`), so the greeting costs two keys before its Yes; 1011's trailing
marker leaves no empty page. The `*: ` style marker that opens each page is not drawn. A page
taller than the window's three rows shows its last three — the state the DS's own scroll leaves
the window in after typing, facility screens having no typing animation.

Tests: `app/facility/tests.rs` drives the flow through the real church on the ROM — the exact
line sequence (a page key before each question's answer), the initial rows (1015 opens on No,
its Enter answers No), the post-write 1013
No going to 1014 without 1015, Yes writing a file whose reload equals the state the run held
and leaving `--save` byte for byte with slot 1 proved equal to slot 0's mirror, No writing
nothing and ending the session, 1015's No asking with 1016, X answering No, the refusal without
a container naming `--save`, and the container itself replaced when no `--save-out` is named,
still reloading. `app/services/tests.rs` pins the pages (the key sequence and the page count the
keys read against the one the window lays out), the DS rectangles and the visible answer cursor.
Evidence: `build/evidence/v3-save-menu/` — the flow log `confession.log`
(`dc81ea6db300`), the write's byte ranges `confession-diff.txt` (`ddfd2b93169a`), the numbers
and words `message-ids.txt` (`11c227fbdac6`) and the whole file `str_ch0.txt` (`9e8411c6ede4`) —
and the drawing on both sides in `docs/app/field-menu.md`, § "The Confession's screen".

## Alltrades Abbey — the vocation change (`<DAMA>`)

Implementation: the screen `crates/dq9-app/src/app/services/vocation.rs`, the rules
`dq9_core::party::Character::change_vocation` / `revoke` and `docs/re/party.md`, § "Changing
vocation and revocation (Alltrades Abbey)". The files are `data/bin/menu/str_dam.gp2`
(`str_dam_en.nat`) and `data/bin/menu/bm_dama.gp2` (`bm_dama_wnd.bin`, `bm_dama_txt.bin` and
`bm_dama_en.bin`).

**The entry** is a talk tag like the shop's: `func_0206f550` (EU `0x0206f560`) strips the
12-prefix table at `0x020f0afc`; slot 9 is `<DAMA>` and slot 10 `<DAMA_SATORI>`.
`func_0206f6cc` case 9 calls `ov_017::021c12fc`, which fills a service record (`0x2e`,
`+0x1e` the mode — 0 for `<DAMA>`, 1 for `<DAMA_SATORI>` — `+0x1f = 0`, `+0x1d = 0xff`) and
queues it (`ov_017::021c1350`); the task dispatcher `ov_017::021a3544` case `0x2e` runs
`ov_017::021c1404`, which allocates the 0x33c-byte screen object, calls
`ov_003::02154720(obj, mode)` and drives `ov_003::02154af4` until it answers done.

**The flow** (`ov_003::02154af4`'s seven-entry step table; step in `svc+0x1f8`, sub-step
`+0x1f9`; a line put up before the step runs, `ov_003::021552b8`):

| step | function | what happens | `str_dam` lines |
|---|---|---|---|
| 0 | `ov_003::021560e4` | loads `str_dam`, `bm_dama`, `str_daj`; flag `0x799` clear → too soon, done (mode 0 only); flag `0x796` set → the two-row menu, else the member list for a change; mode 1 skips the menu and, for a lone member, the who-list | 0, 1; 0, 2; 0, 4 |
| 1 | `ov_003::02156ad4` | window 2: Change Vocation → step 2/3, Revocate → step 4 (or line 66 when no member is at level 99); B → 5 | 4, 5 |
| 2 | `ov_003::02156d40` | the who-list (windows 3–5, a party of 2–4) or the leader alone; the chosen member: fallen → 49, cursed → 8, else 9 and step 3; B → 7 | 6, 3, 49, 8, 9, 7 |
| 3 | `ov_003::0215704c` | window 6: the twelve vocations with a description panel; the vocation held is listed and refused (48); B → 7; Yes/No (10/11) then the prayer (12) and the ceremony; after the change, HP/MP filled and line 13 | 9, 48, 7, 10, 11, 12, 13 |
| 4 | `ov_003::021575dc` | revocation: nobody at 99 → 14 then 66; the member not at 99 → 16; fallen → 17 then 65; cursed → 17 then 18; else 17, 19, Yes/No with the cursor on **No** (B → 20, Yes → 21); after the revocation (22) the first one gives the medal (23, 24, 25) | 14–25, 65, 66 |
| 5 | `ov_003::02158184` | tears the description panel down and ends the visit | |
| 6 | `ov_003::02158214` | abort for a wireless guest (`Session::IsGuest`) | |

The two menu labels and the windows are `bm_dama`'s: `bm_dama_en.bin` is a `0x67` table of
`[index, string]` records — 0–11 the twelve vocation names (Warrior, Priest, Mage, Martial
Artist, Thief, Minstrel, Gladiator, Armamentalist, Paladin, Sage, Luminary, Ranger), 12 Yes,
13 No, 14 "Change Vocation", 15 "Revocate", 16 "Lv. ", 18 "Vocation" and 19–28 the
`<tc1>`…`<tc10>` revocation marks. `str_dam 35 + v` names vocation `v` in the lines (36–47)
and 52 + v its medal (the first revoke), and the twelve words 26–34 and 50–51 are the
"Voice of Vocation" (code 10); no English talk line uses code 10.

**The rules** are in [`party.md`](party.md), § "Changing vocation and revocation": a change
resets nothing and takes the member's own level in the vocation; a revocation needs level 99,
resets only the current vocation to level 1 and no experience, increments its counter at
`+0x186 + v` held to 10, and fills HP/MP. The list is 1–6, then 7, 9, 8, 12, 10, 11 gated by
the event flags `0x113F + v` (`ov_003::02156054`; the table at `0x0217f304` is
`[7, 9, 8, 12, 10, 11, 0]`, `build/evidence/j5-vocations/vocation-order-0217f304.txt`,
`f7d76b89afec`).

**The gates step 0 reads.** `ov_003::021560e4` keeps the mode in bit 0 of `svc+0x1fc`
(`ov_003::02154720`) and reads the literals at `0x02156a90` = **`0x799`** and
`0x02156ad0` = **`0x796`** (`build/evidence/j5-abbey-gates/gate-words-02156a90.txt`,
`14a4d3e6f55a`). Mode 0: substep 2 tests `0x799` and, clear, sets the line and the done step
(the visit starts and ends; a refusal line, not a hidden service); substep 9 tests `0x796` and
enters the two-row menu when set, the member list (`02156d40`) when clear — so a clear
`0x796` hides **Revocate**, not the visit. Mode 1 takes its branch before the `0x799` test, so
`<DAMA_SATORI>` does not require the Abbey to be open; `ov_003::02154720` sets `+0x1fb` when
the party count is not 1, and mode 1 then asks who (step 2), otherwise it picks the leader
(`func_020100a8`) and goes straight to the list (step 3). The list itself is
`ov_003::02156054`: vocations 1–6 written in, then the table at `0x0217f304` — 7, 9, 8, 12,
10, 11 — each appended only when `Flags_Test(0x113F + v)` holds
(`build/evidence/j5-abbey-gates/list-gate-02156054.c`,
`greet-gates-021560e4.c`; `flags 7 → 0x1146`, `9 → 0x1148`, `8 → 0x1147`, `12 → 0x114b`,
`10 → 0x1149`, `11 → 0x114a`).

**The port's entry.** Tag code 9 is `talk::ServiceTag::Vocation(VocationVisit)`
(`talk::service_tag`); code 10 (`<DAMA_SATORI>`) is the same variant with `master = true`.
No line using either carries words, so `Talk::start` hands the tag over without opening the
message window — the same bare-tag branch as a lone `<BANK>` (`bare_service`) — and
`Services::open` calls `open_vocation`, the port of `ov_003::02154af4`'s screen. `Talk::start`
fills the tag's `gates` from the live trigger state (`dq9_core::state::abbey::Gates::read`:
`0x799`, `0x796`, `0x113F + v`), and `open_vocation` models step 0's three decisions. The
real lines are NPC 17's (the Jack of
Alltrades): **record 0 of `X02G0`**, record 1 of `X02F0`, records 0 and 2 to 4 of `X02G0`
and `X02K0`, and records 0, 2, 3, 5 and 6 of `X02Q0` (record 4 there is a story line), each
exactly `<DAMA>`
(`cargo dq9re text --lang en` over `data/scenario/`; `dq9re talk data/scenario/X02G0.gp2
017_en.bin --step 1 --zone 193 --no-triggers` picks record 0, whose slot is
`0xc1` = 193, group 2). Test: `the_abbeys_talk_tag_opens_the_vocation_screen`
(`app/services/tests.rs`) talks to NPC 17 of `X02G0` in chapter G and opens the screen from the
tag through `Services::open`.

**Not modelled by the port**: the three event gates (`0x799`, `0x796`, `0x113F + v`), the
`str_dam` ceremony lines (the screen shows port text), a curse, the per-vocation equipment
blocks, the first revocation's medal, the `0x118B + v` flag and the titles.

Evidence: `build/evidence/j5-vocations/` (`vocation-flow-021575dc.c`,
`vocation-change-0215582c.c`, `vocation-list-02156054.c`, `vocation-dispatch-0206f6cc.c`,
`bm_dama-labels.txt`).

## The bank — `data/bin/menu/str_bank.gp2`

Implementation: `crates/dq9-formats/src/facility/bank.rs` (the file's lines), `crates/dq9-core/src/facility/bank.rs`
(the rules and the amount window's digits), `crates/dq9-app/src/app/services/bank.rs` (the screen) and its
tests `services/bank/tests.rs`. The save word is `Party::gold_in_bank` (`docs/re/save.md`, the writer table).

**The entry.** `func_0206f550` (EU `0x0206f560`; the corpus names carry the USA address) copies a talk line
and strips the tags of a 12-entry table; the table pointer is the literal at `0x0206f6d8`, which holds
`0x020f0afc`. Read on the European ARM9, the prefixes at the table's slots 1 to 12 are `<INN=` (1),
`<CHURCH=` (2), **`<BANK>` (3)**, `<SHOP=` (4), `<LUIDA>`, `<RIKKA>`, `<RENKIN>`, `<LAVIELL>`, `<DAMA>`,
`<DAMA_SATORI>`, `<ARKSANDY>`, `<RIKKAFIRST>`. The strip records the code of each tag it meets (at most
four) and reads a number after the prefix only for the codes 1, 2 and 4: **`<BANK>` carries no number**.
`func_0206f6cc` (EU `0x0206f6dc`) then switches on the code; **code 3 calls `ov_003::0217e300`**, which
fills a task record of **kind `0x11`** (`ov_003::0217e334`) in the game resources (`+0x3730`) and links it
into the task list (`+0x36fc`). The task's update, `ov_003::0217e3b8`, loads the screen object of
`ov_003::021680d4`/`021681c8` and runs `ov_003::02168438` every frame until it reports mode 6. The other
codes call other overlay functions (`<INN>` `ov_017::021bac24`, `<CHURCH>` `ov_017::021ba8e0`, `<SHOP>`
`ov_017::021b2c24`). The switch is `build/evidence/j5-bank/talk-tags-dispatch_0206f6cc.c`, the strip
`talk-tags-strip_0206f550.c` and the record's reset `talk-tags-init_0206f510.c`; the dispatch's `BL`
instructions decoded from the ARM9 image are in `talk-tags-dispatch-bl-targets.txt` (`0x0206f760: BL
0x0217e300` is case 3).

**The caller.** `TalkTask_Update` (`ov_017::021b8e8c`), state 1, after `Talk_SelectLine`: it resets the
record (`func_0206f510`), strips the line (`func_0206f550`) and, when the strip recorded a tag,
dispatches the **first recorded one** (`func_0206f6cc(record, 0)`). If the strip found no tag, or the
dispatch returned non-zero (code 0 or an unknown code), the task goes to state 3 and opens the message
window (states 3, 4, 2…); **if a service was started it goes to state 8**, which plays the same fade
(`func_02094b34`, `0x6f`), waits for it and ends the talk task. So in the original the message window states
are never entered for a line that records a service tag; the service's own task runs instead
(`build/evidence/j5-bank/talktask-state1-state8.c`). What the facility itself draws of the stripped text is
**not read**: the port keeps its window-first order for the inn, the church and the shop, whose lines have
words (unchanged), and drops the window only for the bank's bare line, which has none (below).

**The file.** The screen loads `data/bin/menu/str_bank.gp2` and its member `str_bank_<LG>.nat` (the literals
at `0x02168b34` and `0x02168b38` of overlay 3, in `ov_003::02168654` state 0; the same function loads
`bg_tm.pac` and `cell_inst.pac`, `0x02168b44` and `0x02168b48`). Its 25 messages (English; numbers in the
file's own order): **0, 1, 2** the labels Deposit, Withdrawal, Leave; **10, 11** the amount window's Confirm
and Cancel; 100 a newline; 101, 102 the amount printed with `<G>`; **1000** the greeting (three pages, the
units of one thousand and "no handling fees"); **1001** nothing banked, **1002** the balance (`<val_1>`), both
ending `<ADD>`; **1010** the deposit question; **1011** paid (`<val_1>` the amount); **1012** not that much on
hand; **1013** under one unit on hand; **1014** the vault's room (`<val_1>`); **1015** the vault is full;
**1020** the withdrawal question (`<val_1>` the balance); **1021** paid; **1022** more than the balance;
**1023** nothing banked; **1024** more than the purse can manage; **1030** a changed mind; **1090** the
farewell with nothing banked and **1091** with the balance (`<val_1>`). A line's tag `<LEADER>` is the leader's
name. The speaker is written as `//Ginny//`.

**The state machine** (`ov_003::02168438`, object `+0x4ec`): 0 loads the files (`02168654`, five sub-states);
1 builds the greeting (`02168b50`: message 1000, then 1001 if the account word `+0xf68` is 0 else 1002 with
the number, `<ADD>` so the menu follows); 2 the three labels (`02168cc8`: choice 0 → mode 3, 1 → mode 4,
2 or B → mode 5); **3 a deposit** and **4 a withdrawal**, both `02168d3c` with the question's number (**1010**
and **1020**; `0x02168558` and `0x3fc`); 5 the farewell alone (`02169430`); 6 the end (the function returns
true and the task ends). Every end appends the farewell (`02168d3c` and `02169430` call `0216abd8`: **1090**
when `+0xf68` is 0, else **1091** with the balance).

**The two words.** `Save_UnpackMain` (`0x020a95b4`, `build/evidence/j5-bank/save-unpack.txt`) writes party
`+0xf6c` from `Main+0x2c30` (slot offset 11448) and **`+0xf68` from `Main+0x2c34` (slot 11452)**. The bank
screen's tests read `+0xf68` as the account (message 1002 prints it as the balance, `02168d3c` adds the
amount to it in the deposit branch, takes it off in the withdrawal one) and `+0xf6c` as the purse (`ov_003::02169938` adds a signed amount to it and refuses a negative result). So the account is `gold_in_bank` (11452) and the purse `gold` (11448), as the
documents already said; the order of the two in `save.md`'s copy table (bank first) is the destinations'
order, `+0xf68` before `+0xf6c`.

**The rules** (`ov_003::02168d3c`, constants read from its literal pool at `0x02169418..0x0216942c`):

| literal | value | meaning |
|---|---:|---|
| `uRam0216941c` | 999,999,000 | the account's ceiling (see below) |
| `uRam02169420` | 9,999,000 | a purse at or above it takes no withdrawal |
| `iRam02169424` | 9,999 | the most units the amount window holds |
| `uRam0216942c`, `uRam02169978` | 9,999,999 | the purse's ceiling, `GOLD_MAX` |
| `0x3e8` | 1,000 | the unit (also the divisor of the window's digits) |

*Everything moves in units of 1,000*: the window has four editable digits followed by a printed `000`
(`02169d10`) and the greeting says it (1000).

- *Deposit door* (state 0, `param_3 == 1010`): account ≥ 999,999,000 → **1015**; else purse < 1000 →
  **1013**; else the window opens with its largest amount = purse ÷ 1000.
- *Withdrawal door* (`param_3 == 1020`): account 0 → **1023**; else purse ≥ 9,999,000 → **1024**; else
  the window opens with its largest = min(account ÷ 1000, 9,999 − purse ÷ 1000), and shows 1020 with the
  account.
- *Deposit confirm* (state 2): account + amount > 999,999,000 → **1014** with `<val_1>` = 999,999,000 −
  account; else `02169938(−amount)` fails when the purse is smaller → **1012** and the window asks again
  (digits and amount reset); else account += amount, purse −= amount → **1011**.
- *Withdrawal confirm*: amount > account → **1022**, asks again; else purse + amount > 9,999,999 → **1024**;
  else account −= amount, purse += amount → **1021**.
- An amount of 0 or B on the window → **1030**. *A paid transfer, a refusal that does not ask again and 1030 all
  end in the farewell and leave the bank*: one transfer is made a visit.

**The ceiling on the account is 999,999,000** by the confirm's test (`bank + amount > 0x3b9ac618`). A sum
above it is refused, so the vault can hold at most 999,999,000 after a deposit, and the door at
999,999,000 already refuses. **[hypothesis]** whether the cartridge's own account word can ever exceed
that (a save edited above it keeps its value; the port reads it as it is and refuses deposits).

**The amount window** (`02169eec`, `021696f4`; keys `0x1` A, `0x2` B, `0x10` Right, `0x20` Left, `0x40` Up,
`0x80` Down, `0x400` X): four columns, the cursor on the first; Up and Down turn the column's digit
through 0..9 — except that, once the digits before it equal the largest amount's and the column is past the
first significant digit of that amount, through 0..the amount's digit; **Left on the first column sets the
largest amount, Right on the last column clears it**; an amount above the largest snaps back to it; A or
X confirms, B cancels; an amount of 0 is a cancel. Which of Up/Down is +1 and whether the cursor wraps round
the columns are **[unknown]** (the widget `func_0205bf58`/`func_0205d794` was not read): the port has
Up = +1 and no wrap (`dq9_core::facility::bank::Amount`).

**Where the line is.** `<BANK>` occurs once in each of the 48 talk files `R01`..`R04` × `C D E G I J K L M N
O Q` (`build/evidence/j5-bank/bank-lines.txt`), always as NPC 212's record 0, and as the **whole** line:
`212_en.bin#0: <BANK>` — no text and no `<ADD>`. The `R01`..`R04` families are the four Stornway rooms
(`R01M01` "Lobby Interior 1", …, `docs/re/maplist.md`). The talk file's letter is
`"ABCDEFGHIJSTKLMNOPQ"[chapter − 1]` (`TalkTask_Update`), and each of `R01`..`R04` exists for the letters
`B C D E G I J K L M N O Q` only (read over the English text dump): **there is no talk file for `A`, `F`,
`H`, `S`, `T` or `P`** (chapters 1, 6, 8, 11, 12 and 18), `B` (chapter 2) has the file but no bank line, and
the twelve letters `C D E G I J K L M N O Q` — **chapters 3, 4, 5, 7, 9, 10, 13, 14, 15, 16, 17 and 19** —
carry the bank line. **The chapter 2 area the pilot plays has no bank.** The caller dispatches a recorded
service tag without opening the message window (§ "The caller"), and the line has no words, so the port
opens the bank screen as soon as the line is chosen (`Talk::start`, `is_bare_bank`): no empty window, and
the conversation's end (trigger event 1) waits for the screen like any service's. A line that has words
before a `<BANK>` would still open its window first (none is known).

## Treasure — `data/scenario/treasure.nsarc`

268 members: one `<map>.bin` per map with treasure, plus `randTBox`, `randTD` and `randTTT`.
Each map member is a tagged data table: the date strings, a `0x66` record holding **the
game-wide number of the file's first treasure**, then `0x67` records of 3, 5 or 6 values
(wiki *Treasure*; the reader `facility/treasure.rs`).

**Measured over the 268:** 265 map members (the three random tables have no `0x66`) and 847
treasure records, whose spans run **0 to 846 without a gap or an overlap**; 151 records have 3
values, 464 have 5 and 232 have 6. The wiki's counts (145/448/228) were taken while `M09M05`
and `D13M02` were misread as empty: each holds 16 records, its first word being the record
count 16, which a decompressor takes for an LZ10 header.

Value 0 packs **the container's id** in its high half and, in its low half, the item, the gold
or the rank. Value 1 is the kind word, read by `LootManager_CreateContainer` (USA
`0x0207ba90`, `src/World/LootableContainer.cpp` of the decompilation):

| bits | meaning | measured over 847 |
|---|---|---|
| 4–6 | 0 red chest, 1 pot, 2 barrel, 3 cupboard, 4 blue chest | 167, 279, 185, 151, 65 |
| 2–3 | 0 nothing, 1 gold, 2 item, 3 monster | 686, 16, 145, 0 |
| 0–1 | 0 none, 1 a thief's lock, 2 a magic lock | 841, 6 (all thief), 0 |

No record holds a monster: the three mimics come from the random tables alone. The six locked
chests are all a thief's lock (`C01M16`, `M05M05`, `M08M07`, `M09M05`, `M09M14`, `S08`; wiki
*Getting-around*). A locked chest returns `Locked(kind)`; the unlocking (the ultimate, the
thief's and the magic keys, lines 41 and 43) is not modelled.

Values 2 to 4 are the position, **in world units** (the map's placements and collision), and
value 5 a facing (INFERRED radians); one position or facing may be written as a whole number
and another as a float — `M01M08`'s blue chest has `0` for its facing. The loader scales them
itself: `LootManager_CreateContainer` (EU `0x0207baa0`) copies value 0 and the kind, reads
values 2–5 as `Script::Parameter`s (three for a pot or a barrel, four for the others) and
converts each to `fx32` — `Int << 12`, or `Float × [0x0207bcd0]` = `4096.0` — before it
registers the object. The reader `coordinate()` therefore keeps the values as they are; a
division there would be wrong.

Checked against the maps' own collision (`CollisionWorld`, built from the models, independent
of the treasure file), floor at `(x, z)` versus the record's `y`: `M01M08` #25
`(4.32, 1.17, -3.02)` → 1.170; `M01M07` #21 `(-4.05, 0.16, 2.65)` → 0.160; `D01M01` #29
`(22.99, 1.26, 0.08)` → 1.260; `M01M04` #18 `(-2.93, 0.15, 4.86)` → 0.155; `D01M03` #32
`(0.01, 0.95, 22.16)` → 0.947; `C01M16` #72 `(13.75, 0.1, -37.03)` → 0.100. Residuals of the
four candidate scales, `|floor(x/S, z/S) - y/S|`: raw ≤ 0.005 on all six; `/4096` 0.099 to
1.259 (no floor at all for `C01M16`); `/256` 0.097 to 1.254; `/64` 0.080 to 1.241. The nearest
`.bmdj` placement is always the block's base model at the origin, which is why a
nearest-placement metric would favour `/4096`: the containers are not map placements but
`LootableContainer` objects made by that loader, so the floor test is the independent join.
Evidence: `build/evidence/j4-field-containers/scale-residuals.log` (`c135a8c6a220`, the six
records and four scales) and `scale-loader.log` (`43b61c1d3064`, the loader's `<< 0xc`, `_fmul`
and `ToFloat` arms).
The three-value records have no position: value 2 is the room's cabinet less one in the
village (**[hypothesis]**, wiki *Treasure*, § Layout).

### What remembers an open

`func_ov017_021adcb0` (flags at `0x021ae528`–`0x021ae58c`) sets **`0x212 + id` for a red
chest**, for ever, and **`0x79e + id` for anything else**; the field's start clears the 700
flags from `0x79e` (`func_ov017_0218b688`, `0x0218c180`: `func_0206dfe8(bank, 0x79e,
0x2bc)`), exactly the ids 0 to 699 of the non-red containers. So a red chest never refills and
a pot, barrel, cupboard or blue chest does, at every game start. `Treasure::flag` returns the
index; `facility::treasure::field_reset` the range to clear.

### The random tables

`randTBox`, `randTD`, `randTTT`: a `0x6A` record with the row count and one `0x69` row per
line, each row one word — bits 26–31 the rank, 23–25 what it gives (1 gold, 2 item, 3
monster), 7–22 the gold, the item's id or the monster's number, 0–6 its weight (wiki
*Treasure*, § Random treasure).

| table | rows | ranks | weights a rank |
|---|---:|---|---|
| `randTBox` (a blue chest) | 68 | 1–5 | 100 |
| `randTD` (no village treasure's) | 162 | 1–10 | 100 |
| `randTTT` (a pot, barrel, cupboard) | 98 | 1–20 | 20 to 50, the shortfall the chance of nothing |

A draw is `func_02032370(100)` — the game's `rand_below(100)` — taken against the rank's rows
in file order (`LootDistribution::Sample`), the weight summed until the draw falls under it;
past the rank's total, nothing. Rows 38 to 40 (a cannibox, a mimic, a Pandora's box) are a
battle, not a gift: `Opened::Monster`. Measured: all ten monster rows are in `randTBox` ranks 4
and 5 and `randTD` ranks 3 to 10, none in `randTTT`; `randTBox` rank 1 is ten rows summing to
100, so a blue chest always gives something.

## The field menu and the facility screens (application)

Implementation: `crates/dq9-app/src/app/services.rs` (the screens and their state),
`app/services/transfer.rs` (bag ↔ held slots, equipment) and `app/services/tests.rs`; the
service tag is caught in `crates/dq9-app/src/talk.rs`. The rules stay in `dq9_core::facility`;
this layer is the ROM tables, the cursors and the commands' effect on `Party`.

**Opening a facility.** `Talk_SelectLine`'s chosen text is scanned for `<INN=n>`,
`<CHURCH=n>` or `<SHOP=n>` before `Msg_Compile` drops the tag
(`dq9_formats::message::SKIPPED`). When the line ends (`<END>`, `<CLOSE>` or `<ADD>`), the
conversation's `Ended` is held back and the screen of that number opens; trigger event 1 and
the talk counters fire only after the screen closes, which is the order of the game's talk
task. The map's talk triggers, conditions and counters are unchanged.

**Field menu.** `I` on the field (not while a conversation, event or battle runs) opens:
Items, Equipment, Attributes, Spells, Close. `Enter`/`Space`/`Z` confirm, `Backspace`/`X`
cancel, the arrows or `WASD` move. Movement and roaming are frozen while any menu or service
screen is open, and a map change or a replaced session closes the menu and clears its input.

**Misc. → Allocate Skill Points** (entry code 2, label 4003, `ov_002::02166168`; the overlay is
`ov_013`, `docs/re/battle-data.md` § "Spending skill points"). Implementation:
`crates/dq9-app/src/app/services/skillup.rs`, tests in `skillup/tests.rs`. The window lists the
five trees of the **leader's** vocation (`func_020dd11c`) with their `str_su` names (101 to 126),
the invested points, `+added=total` and the cost of the next panel, and the free pool in the
title ("Allocate Skill Points", `str_su` 10008). Up/Down pick the tree, **Right** adds a point and
**Left** takes one back (only points added since the last commit; the tree stops at 100 and the
pool at 0), **Enter** commits through `dq9_core::skillup::invest` (the totals and the pool change,
the panels reached are learned) and **X** discards what was added and returns to the Misc. list.
Committing says the first learned panel's `str_gskl` line (`<ACTOR>`, `<val_1>`, `<str_2>` and
`<str_3>` resolved, **[hypothesis]** for the last two; any other tag stays visible) and the count
of the others. The panel bits reach the battle's Abilities list through `Data::skills_known`.

**Not modelled** (a divergence, not the original's behaviour): the member picker (the leader only),
the stylus, the Yes/No questions of messages 1000 and 1001 (Enter commits, X discards), the
original's layout (the window is the port's own), the `<tc>` colour tags and the learned-panel
announcement's other lines. **Enter with nothing added** stages the points the tree's next panel
needs (a port convenience). The change is to the live party: no save is written; the Quick Save and
the Confession write it as before. The Misc. list's three enabled rows are **Tactics**, **Allocate
Skill Points** and **Quick Save** (`Services::misc_rows`); the other six draw greyed.

**Misc. → Tactics** (entry code 1, label 4002, description 4021; `ov_002::02166168` case 1 sets state
`0x18`, a list of three rows **[hypothesis]**: tactics, formation, colours; state `0x19` is the list of
six tactics). Implementation: `crates/dq9-app/src/app/services/tactics.rs`, tests in `tactics/tests.rs`.
`Screen::Tactics` is the second list reached directly: the party's members, one row each with the
member's current tactic (the hero's row greyed **[hypothesis]**: `func_020a95a4` resets it to 5 at every
load), then the six tactics with the ROM's labels (`str_tm` 4252–4257, title 4250 "Set Tactics").
Up/Down move, **Enter** on a companion opens the six, **Enter** on one writes `Character::tactic` (live,
and the next save through `GameState::write_into`) and returns to the members, **X** goes back a list
and then to the Misc. list. The formation and colour screens are not modelled. In a fight the
companions whose tactic is not Follow Orders are not asked at the command entry: the engine chooses
at their turn (`docs/re/battle.md`, "The companions' tactics").

**Containers.** Implementation: `crates/dq9-app/src/app/services/containers.rs`; the rules
are `dq9_core::facility::treasure`. A map load reads `<map>.bin` of `treasure.nsarc` and the
three tables. The action key with no conversation, event or menu tries a container **before**
a conversation; the target is the nearest record with a position inside the talk partner's
1.5-unit square and within a right angle of the hero's facing (`treasure::nearest`), earlier
in file order on a tie. **[hypothesis]**: the cartridge reaches a container as an examine
object; the treasure record carries no talk zone, so the port uses the talk partner's range
and facing on the ground plane.

The join is the record's **world** position (above): the map's collision floor at its `(x, z)`
is at its `y` (residual ≤ 0.005 on `M01M08`, `M01M07`, `D01M01`, `M01M04` and `D01M03`), and
the ROM test `a_record_position_is_the_world_position_of_its_floor` pins it. The `.bmdj` has
**no placement at a treasure's position** (checked on `M01M07`, its pot and two barrels,
`M01M08` and `D01M01`): the cartridge's `LootableContainerManager` creates the container at
run time from the record (`LootManager_CreateContainer`, which converts the record's world
values to `fx32` itself). The port draws no container model, so there is no placement to hide;
the flag alone stops a second open in the same session. A cupboard's record has three values
and no position; the cabinet join is **[hypothesis]**, so those records are counted in the
load line and never reachable.

The open draws from the **world** generator (`App::world.random`, `GetBTRandom`,
`0x020741e0`) at the open, the same choice as the field's item and spell actions; the
generator is **[hypothesis]** (the core rule, § "The random tables" and its two open
questions). The `--screenshot --input` preview has no field world and uses `Random::new(0)`,
which its line prints. A red chest sets `0x212 + id` for ever; a pot, barrel, cupboard or blue
chest sets `0x79e + id`, and `treasure::reset_field` clears the 700 at the field's start (a
session start restores a save's flags, then clears them). The gift is applied to `Party`:
gold to the purse, an item to the bag with its obtained flag (`State::obtain`); a full bag is
reported and the flag stays set. A **locked** chest shows its lock and sets no flag (the keys
are not modelled). A **monster** row (the mimics, 38 to 40) opens nothing and gives nothing:
it is shown and logged, no battle starts, and its flag is cleared so the container stays and
the unmodelled battle is not swallowed; the container battle's stage and event request are not
read. The window's text is a placeholder line (`Taken::text`), not the event script's words.

Tests: the core unit tests cover the selection, one-shot vs refill, locked refusal and an
empty rank; the ROM-backed tests in `app/services/containers.rs` read the village pots
(`M01M04`), the leather-shield chest (`D01M01`), the 210-gold chest (`D01M03`), a locked chest
(`C01M16`), a short `randTTT` rank and the cupboards of `M01M03`, and assert the flags, bag
and purse rather than any wording.

Evidence (`build/evidence/j4-field-containers/`, manifest `manifest.json`): gold chest
`chest-gold.png` (`622c34bfdc02`), leather-shield chest `chest-item.png` (`dbf34a24402b`),
pot `pot.png` (`74c2c054cd03`), the same red chest and pot refused again
(`chest-already-open.png`, `be691a6f1acc`; `pot-already-open.png`, `ed84f0b2e951`), the
thief-locked chest (`chest-locked.png`, `eaf8d945a066`), and the test logs (`tests-app.log`,
`75ceea88d7fb`; `tests-core.log`, `632cb77fc4ad`). The captures come from `--screenshot
--input`, the preview path: its log says the party is not updated, and the purse/bag changes
are asserted by `the_app_takes_the_gold_and_refuses_the_red_chest_again` and the item test.

**Items.** The list is the bag's non-empty slots in bag order, then the leader's eight held
slots (each one item, `7578 + 18 i`). `Enter` uses the item on a chosen party member,
`H` puts the bag item under the cursor into a chosen held slot, `T` takes a held item back.
A transfer is exactly one copy: `Bag::remove` (first stack, order kept) into the chosen slot;
a held slot that was occupied hands its item back to the bag in the same command, so a full
bag refuses the swap rather than losing a copy. `Bag::add` returns true when it clamps a 99
stack, so the transfers preflight the real destination (`bag_can_store`: an existing stack
below 99, else an empty slot) before mutating; a failed swap restores the chosen copy, and a
99 stack plus the held copy keeps all 100 copies. Removing the only copy of the chosen item
frees its slot and lets the old piece in. Duplicates and the other slots keep their order. A field use runs the item's action record through
`dq9_core::battle::resolve_action` on the target (the range table, the healing cap, no MP
cost for a herb), and the source is spent only when that action **changed something**: one
copy from the bag stack, or the chosen held slot when the item record's `+0x08` bit 19
("used up", `Item_IsConsumed` = `func_020ddb20`, EU `0x020ddb30`) is set and the field menu's
consumer runs, followed by the hole compaction (`func_0208386c`, EU `0x0208387c`). The rule is
the same as the battle's applied counter, read on the field path: `func_ov002_021536ec` runs
the action's handlers and returns whether one changed something, and only a non-zero result
reaches `func_ov002_0215a7b4`, which spends the copy (bag or held slot); the item menu itself
is `func_ov002_02157634` (overlay 2). A herb on a member at full HP is therefore **kept**, and
a revive on a living member or an antidote with nothing to cure likewise. Only field actions of
kind 2 (heal) aimed at the party are offered; other tools are refused with a message. The
field menu's own "nothing happened" line was not read; the copy is kept silently.

**Generator of a field action.** `App::service_button` passes `&mut self.world.random` into
`Services::press`, and `Services::apply` hands that same `Random` to
`dq9_core::battle::resolve_action` for both the item and spell arms. A field item or healing
spell therefore draws from the **shared world generator** — the one encounters and roaming
also use — not from a battle's separate generator (`re/battle.md`, § Generators). The
original field call site is **not established**: the item helper `func_020ddb38` (EU
`0x020ddb48`) accepts a `Random*` and uses that pointer for its 25 % draw, falling back to
`GetBTRandom()` only when it is null, but Ghidra finds its only xref from `ResolveAction`
(`ov_024::021eb5d0+0x2214`), not from the field menu; the held-slot consumption helper
`func_020ddcbc` (EU `0x020ddccc`) takes no `Random*`. Whether the cartridge's field menu passes
a world or battle generator is **[hypothesis]**; the app's shared-generator wiring is an
implementation choice. Consequence: a field heal or item advances the encounter/roaming draw
stream in continuous play.

**Equipment.** The eight slots list what the leader wears; `Enter` offers the bag's items of
that id band (helmets 12, armour 13, gloves 15, leggings 16, shoes 17, accessories 18,
weapons 19–20, shields 21) plus "Take it off". The chosen item leaves the bag and the worn one
comes back; when the bag cannot take the old piece nothing changes. The `Character` equipment
is the source of truth for battle numbers; after the menu closes `AnimatedScene::replace_hero`
rebuilds the hero in the same scene model and instance slots at its live pose and gait. The
new rig is built in a detached scene first, so a failed resource leaves the old rig and
storage untouched. Matching textures are reused, unreferenced hero texture slots are released
to 1×1 placeholders (other models' indices never move), and only textures beyond those slots
are appended. The field's cast, talk counters, doors, camera, events and generators stay as
they were. The regression `app/services/tests.rs`
(`changing_gear_rebuilds_the_hero_without_reloading_the_field`) changes torso gear through the
menu, observes the drawn vertices change, alternates two outfits 20 times with stable hero
instance, model/instance/texture counts and bounded texel bytes, checks other actors' poses
and texture references, and verifies a failed replacement is transactional; the map-load
journal, talk counter, a field flag, the world generator, the event list and the hero pose do
not change. It fails on the old `load_map` refresh (`setgear-before.log`/`setgear-after.log`,
`b043a8eb6bf4`, `5f51d1db3cb5`). The weapon and shield are not parts of `HeroLook` and do not
change the model.

**Who may wear it** — `Equip_RefusalMask` = `func_020dd4c4` (EU `0x020dd4d4`), read on the
European ROM. It returns a bitmask of reasons, zero meaning yes: `0x001` a weapon or shield
whose skill tree the character has not got, `0x002` an armour **whose vocation bit is clear**,
`0x008` a category above 7, `0x010` the record's word 0 bits 30–31 above `live[0x186 +
vocation]`, `0x020` no such character, `0x080` sex, `0x100` word 0 bits 29–30 nonzero and the
member not the protagonist, `0x200` no entry. The vocation test is `(1 << (vocation − 1)) & mask & 0xfff`,
applied only to categories 2 to 7, and a vocation of 0 (the Guardian) wears anything. The mask
is **word 1 of the item's stats entry** (the 32-byte entry the record's `+0x00` indexes, at
`+0x04`); measured over the 1,178 European records: all 313 weapons and shields have bits 0–11
clear, all 52 accessories `0xfff`, holy mail (13200) 0x100 with bit 27 (male) and holy femail
(13603) the same bit with bit 28 (female). The app reads it with the item's record (category
`+0x08` low nibble, mask from the stats entry) and refuses a confirmed unwearable piece with
`str_eq` line **10004**, "Members of this character's current vocation can't be equipped with
this item."; nothing leaves the bag. Not modelled: the skill-tree rule for weapons and shields
(the Omnivocational panels and the vocation rows at `0x020ee748`, which no save here holds),
the `0x010` rule (word 0 bits 30–31 against `live[0x186 + vocation]`; what it compares is
**not established**), sex, and the hero-only bit — the app equips the leader only, who is
the hero. The cursed bits and their lines (11004, 11005) belong to the equipment screen and
are not shown here; the worn-cursed pieces are what Benediction takes off (below).

**Attributes.** The rows show each member's level, HP/MP and the numbers
`Character::fighter` computes from the level table and worn items (attack, defence, agility,
deftness, magical might), so the page follows an equipment change immediately.

**Spells.** The leader's healing spells are the actions `spelltable.bin` learns by the current
vocation and level, filtered to kind 2 and aimed at its own side and validated against a
party fighter. `Reach::All`/`Group` (Multiheal) resolves once against every living member in
party order and skips the single-target screen; `Reach::Actor` is the leader; `One`/`Attack`
asks for one member. Dead members are never targets (the cursor skips them and a forced
Confirm shows a refusal), and a dead leader has no enabled spell or item command. A cast
spends the action's real MP cost once and applies every resolver outcome; MP is held below
what the member has. The same reach mapping drives a kind-2 field item, not an action-number
special case.

**Shop.** `<SHOP=n>` reads `shopdata1.bin` and the two price words of `itemdt_*`; 32 is the
village shop. Buy mode lists the 18 stock slots with the ask price (`rate` 100), sell mode the
bag's items with what the shop gives. `Enter` buys or sells **one** copy through
`dq9_core::facility::shop` (99 a stack, 152 bag slots, 9,999,999 gold); `Left`/`Right` switch
mode, `X` leaves. A partial purchase is still **[unknown]** and is not offered.

**Inn.** `<INN=n>` reads `str_in<n − 1>`; the menu is Stay/Rest/Cancel by day and Stay/Cancel
at night (`dq9_core::facility::inn::menu`), priced the head's price (message 10000) times the
living. The choices and their labels are frozen together and refreshed after a Stay/Rest, so
a displayed Cancel cannot become Rest. Stay sets the clock to the day's start and Rest to the
night's, heals the living's HP and MP, never raises the dead; the application's time, lighting
and trigger `time_of_day` follow. The keeper's lines 1010 and 1011 are shown in turn; on the
paid/closed notices X advances or closes exactly as Confirm does, so no stale menu is
reachable. 1020 too poor mutates nothing and 1090 leaves. The retail labels 0/1/2 and price
line 10000 are required at open (a missing or empty one is an error); an explicit price 0
(inn 15) is a valid free stay.

**Church.** `<CHURCH=n>` reads `str_ch<n − 1>`; the menu is its non-empty labels (the
Observatory's missing Resurrection and Purification, the adventure log's Confession). Divination
is free, shows its 1021/1022/1023 notice (1023 **[hypothesis]**) and returns to the service
row; `<TARGET>` is the member's name, and `<str_2>` takes the church file's vocation label
(message 30 + vocation) when it exists — the Guardian's message 30 is in no European file,
so its tag stays visibly unknown. Resurrection, Purification and Benediction ask the member
and its price (1061), then execute `church::cure` with the caller's `MemberStatus` bits
(dead = HP 0) and charge the party; a NotNeeded refusal also names the member. The Confession
runs its own state 3 with the file's lines 1010 to 1090 (`re/facility.md`, § "The Confession"
above): "Yes" writes the live state into the save's current normal slot, sealed and mirrored,
to `--save-out` or the `--save` container itself; "No" records nothing. Without `--save` there
is no container, so the window says why and nothing is written. 110, the original's last line,
returns the interactive app to the title screen (`App::end_session`); a headless run only sets
`session_over` and keeps its steps. The title's rows are in
[`app/title.md`](../app/title.md).

**Benediction's unequipping** — `Church_CureFlow` = `func_ov003_0215a740` (overlay 3), state 5,
read on the ROM. After `func_02048418(member, 4)` clears the cursed bit it walks the eleven
in-RAM worn entries (`member+0x150+0x194+0x20 i`). Places 2, 3 and 4 are skipped: the slot
table at `0x0217f39c` is `00 01 ff ff ff 04 05 06 07 08 09`, so they index no save slot. Every
remaining entry whose word at `+0x08` has **bit 18** set — tested as `(word & 0x7ffff) >> 18`
— goes into the bag with one copy (`Bag_Add` = `func_0207c378`, EU `0x0207c388`, count 1 and
its category) and its place is cleared (`func_02052d7c`, EU `0x02052d8c`, item id and `-1`).
The eight kept places are exactly the app's eight equipment slots. **Measured over the 1,178
European records: ten pieces carry the bit** — 12184 skull helm, 12794 Hades' helm, 13307
nightmare gown, 18031 terrible tattoo, 18032 skull ring, 18038 reckless necklace, 20311 demon
whip, 20312 archdemon whip, 20913 oh-no bow, 21393 ruinous shield; all armour, accessories, a
whip and a bow, no tool. **No line announces the removal**: the branch's own words are the
prayer 1051 before it and 1070 after; the cursed-item lines of `str_eq` (11004 "…is cursed, and
cannot be unequipped", 11005 "Oh no! … is cursed!") belong to the equipment screen. The app
passes the record's bit to `church::cure_with`; a bag with no room leaves the piece worn (the
original does not test the add, and losing it would not be observable).

**The coffin line** — `str_ch` message **1100**, "Praise be! To see that you would trouble to
bring a fallen companion all the way to our church! … we will have your companion back to
life…". All eight church files carry it; `str_ch3`, the Observatory, is the developers'
placeholder `THIS IS A BUG / THIS LINE HAS BEEN CUT`, and `str_ch4` (Dourbridge)/`str_ch5`
(Batsureg) say it in their voices — `str_ch4` names the price: "this resurrection's on the
house". The quick line is `1080 + mode` (`Church_QuickLine` =
`func_ov003_0215af9c`, state 10), so the coffin greeting is **mode 20**; the greeting reaches
state 10 only for mode 1 or 2, the builder (`func_ov003_02158bb8`) resets the mode to 0, and the
only setter found (`Church_SetMode` = `func_ov003_02159174`) is called by the wipe-out task
`ov_017::021ba998` with its own mode (2 at Angel Falls → 1082). **No code sets 20**: the coffin
greeting is unreachable in the retail flow. State 10 only shows the line and then ends the
visit (state 11); it performs **no resurrection and charges no price**, so the text's promise
is a design stub. The church's paid Resurrection (1030/1031, ⌊(L² + 20) / 20⌋ × 10) remains
the only way the modelled facilities raise the dead; the coffin line is a constant
(`facility::church::COFFIN_LINE`) with no screen of its own.

**Wipe-out.** `App::wipe_out` (battle end, `app/fight.rs`) heals, halves the purse and loads
the revival map; `App::wipe_out_arrival` (`app/flow.rs`) then reads `chur_messet.bin` through
`facility::church::VoiceTable`, and a voice other than 3 opens `Services::open_priest`: the
church's mode-2 screen with line 1082 of `str_ch<voice - 1>`, which a key closes before the
party gets control. Voice 3 opens nothing. The line keeps its bytes (`*:` is drawn, as the
game's `MsgWin_ParseSpeakerName` only sets an arrow byte for it); the window is the notice's
geometry **[hypothesis]**. The gold halving has no line (above).

**Bank.** `<BANK>` opens `Screen::Bank` (`app/services/bank.rs`; the rules in
`dq9_core::facility::bank`, § "The bank" above). The talk line's tag is caught by
`talk::service_tag` — now the **earliest** tag of the line wins, as the original's strip tries its table
at every `<`, where it used to be the first tag *kind* — and the conversation's end waits for the screen like
the other services'. Flow: the greeting's pages (1000), the balance line (1001/1002) with Deposit,
Withdrawal and Leave (Up/Down, Enter; X leaves), the amount window (Up/Down turn the column's digit,
Left/Right move the column, Left on the first column takes the largest amount and Right on the last clears
it, Enter confirms, X cancels), one line for the answer and the farewell (1090 with nothing banked, else
1091 with the balance). A paid transfer, a refusal and a cancel all end the visit, as in the original;
the two refusals that ask again (1012 and 1022) reopen the window on 0000. The bank's two words are
`Party::gold_in_bank` (11452) and `Party::gold` (11448); the field's HUD reads the purse as it always did.
**Not modelled**: the stylus, the DS's separate gold window and the original's layout (the window is the
port's own, like every facility screen here), and the amount window's Up/Down direction and column wrap,
which are **[unknown]**. **No bank is reachable in the chapter 2 area the port plays** (the bank line exists
for chapters 3, 4, 5, 7, 9, 10, 13 to 17 and 19 only, § "The bank"); the tests drive the screen from the real
line read from `R01C0`, NPC 212, not from a
walked route. The change is to the live party: no save is written; the Quick Save and the Confession write
the account with the purse (`GameState::write_into`).

**Open.** The window geometry, colours and title/footer are **[hypotheses]**: the menu uses
the field message window's rectangle grown to the DS screen, drawn on the screen the field
does not use. The field action of an item is the record's first action number, read here
because the battle's second one is the one `battle_action` uses; the field and battle records
of the medicinal herb both name action 255. Which `<Target0>`/`<val_n>` a line wants is
substituted for the service lines (member name, living, price); other name tags stay
`[tagN]`. The inn's guest lines are not modelled. The native
smoke drives real windows; the browser capture is the coordinator's.

## Open questions

- **Which generator draws**: this model draws from the **world** generator
  (`GetBTRandom`, `0x020741e0`; a `dq9_core::battle::Random` and `next_max(100)`), where the
  wiki names `func_02032370(100)` and `docs/re/encounter.md` reads that function as the C
  library's `rand`. **[hypothesis]**: which of the two the cartridge drains is open.
- **When it draws**: the cartridge draws a container's contents when the map loads (one draw a
  container, `LoadZoneContainers`), so the draw sits in the stream before the open; here the
  draw is made at the open. Same distribution, different generator position.
- The kind-0 `0x0` records (six of them, value 0 all 0) and what the high half of value 0 is.
- Which kind is a chest, a pot or a barrel: only `0x30` = cupboard is read, `0x10` pot and
  `0x20` barrel are INFERRED.
- What `unknown_2` counts outside the village; whether a rate touches what a shop gives;
  whether the shop offers a partial purchase.
- The field menu's own no-effect line (the copy is kept silently) and whether the church
  would show anything for a coffin if mode 20 were ever set.
- The Quester's Rest counter's own Stay/Rest menu (`<RIKKA>`, `str_rkm` 92, `str_rki`'s
  lines), the counter's canvassing and guestbook, and the inn's guest lines (no session
  here). Patty's party management is modelled (§ "Patty's Party Planning Place").

- Field-menu and facility screens (`build/evidence/j4-field-services/`, native windows on
  the European ROM, `manifest.json`): `field-menu.png` (`6669e1ad98e4`), `items.png`
  (`e96b6fecfcdb`), `held-swap.png` (`86384dc0755b`) and `held-use.png`/`held-use.log`
  (`298cdf4a7336`, `e6f548be5b7b`: "field held item 22000 … slot 0 spent"), `equipment.png`
  (`f0d25fe2a8aa`), `attributes.png` (`0379109e4882`), `spells.png` (`70a5ed97296d`),
  `shop-menu.png`/`shop.log` (`9492670c4a11`, `bbc4016b7d65`: herb asks 8, refused with no
  gold), `inn-menu.png`/`inn.log` (`014f49f282d9`, `d3cabdd4452d`: "Stay price 5 for 1 bed"),
  `church-resurrection.png` and `church-result.png`/`church.log` (`92efb6ac5ddc`,
  `c9b254acc879`, `8b00f88b9f0b`: Resurrection on a living member returns the line).
- Paid and refused services, driven in the window with an explicit **throwaway synthetic
  party** (gold 100 or 0; HP `10/40`, `0/30`, `20/30`; MP `1/9`, `0/9`, `7/9`), then removed
  with its native flag: no save was modified and no debug/give API remains. `shop-paid.log`/
  `shop-paid.png` (`c47eaba03983`, `cecbfc5c446c`: gold 100 → 92, herb in the bag, 1);
  `shop-poor.log`/`shop-poor.png` (`c47e89dad887`, `ca111329841f`: refused, gold 0, bag 0);
  `inn-paid.log`/`inn-rested.png` (`57324a991daf`, `94a10396507b`: night clock 0 → 210, gold
  100 → 90, living `40/40` and `9/9`, the dead stay `0/30`); `inn-poor.log`/`inn-poor.png`
  (`f428c3fd3a33`, `385fafc4f8d1`: price 10 for two beds, gold, clock and the three members
  unchanged, the ROM's too-poor line); `revival.log`/`revival-price.png`/`revival-done.png`
  (`34ba1a43b1ac`, `7823943a2133`, `39dc17c14e4d`: member 2 at 0 HP and level 10 comes back
  at `30/30`, 60 gold paid, gold 100 → 40, `<TARGET>` replaced by its name);
  `revival-poor.log`/`revival-poor.png` (`db767cbd7c97`, `07a886c61d3a`: refused, HP 0, gold
  0). The same transitions remain covered without a window in `app/services/tests.rs`.
- Review-driven surface evidence: `divination-result.png`/`divination-return.png`
  (`044932510558`, `f3e473277da6`: the 1022 line names Hero and "minstrel", then returns to the
  Divination row), `inn-night-x.log`/`inn-night-x.png` (`31507e7fc45b`, `3c72616e0872`: one
  Stay charge, X shows 1011 and no Rest), `multiheal.log`/`multiheal-after.png`
  (`a691caa6479f`, `6592d06768ea`: action 34 heals members `[0,1]`, dead skipped, MP once),
  `fullheal.log`/`fullheal-list.png`/`fullheal-after.png` (`8a7e036ac72c`, `7fb70e831bf0`,
  `c24ecb26688e`: action 33, HP 20 → 80, MP 100 → 76), `dead-actor.log`/`dead-actor-refusal.png`
  (`1db5b20d3292`, `f9f2c74e00c2`: visible refusal, nothing spent). Web canvas smoke on the same
  wasm build: `web-field-menu-canvas.png` (`5baa467cd031`) and `web-spells-canvas.png`
  (`c7a3950647cd`), with `web-smoke.log` (`d35afe4cfb87`). After
  the rebase onto the GPU-fixed main, the field menu was captured again
  (`field-menu-rebased.png`, `76f62ffeec95`); the paid and revival runs above are from the
  services commit they prove, before that rebase.
- The field menu rules (`build/evidence/j4-field-menu-rules/`, `manifest.json`):
  `ghidra-field-item-use.txt` (`511193376ff9`) — the item menu `func_ov002_02157634`, the
  action applier `func_ov002_021536ec` and the consumer `func_ov002_0215a7b4`;
  `ghidra-item-rules.txt` (`c07e96712a9d`) — `Item_IsConsumed`, `Item_ConsumeHeld` and
  `Equip_RefusalMask`; `ghidra-benediction.txt` (`b4b35b097d41`) — `Church_CureFlow`;
  `ghidra-coffin.txt` (`183bdad7ffbc`) — the quick line, the mode setter, the builder and the
  wipe-out caller; `slot-table.txt` (`0eda93d59e6a`) — the worn-place table at `0x0217f39c`
  and the church's line words; `item-rules.txt` (`469352ec8756`) — the ten cursed records with
  their names, the mask checks over the 1,178 records and line 1100 of the eight church files,
  printed by `item-rules-probe.py` (`16494e492f46`); and the route pair
  `route-before-checkpoints.jsonl`/`route-after-checkpoints.jsonl` (`8ce4af30e497`, 972
  checkpoints, byte-identical; `route-before.out` and `route-after.out` are byte-identical
  too, `b97be937ab35`).

## Trigger action 180 — a set battle's own revival map

`Trig_RunAction` case `0x50` (EU `0x020633ac`; the wiki's USA `0x0206339c`, inside
`func_02061c04`), read on the European ROM:

- `func_02046b60(gameres+0x36fc, 10)` must find the **battle task** (kind 10);
- `func_0x021b8478(gameres+0x3718)` gives the **battle request**;
- `func_020a3694()` must be non-zero; the wiki reads this test as **a set battle** (the
  request's `+0x0c` then holds a battle number);
- if the request's `+0x0c` equals the action's argument (`180 : b, m` stores `b` as the
  argument), its **`+0x22`** (the battle task's `+0x3e`) receives **`m`**, the parameter's
  high half (`func_0205ec70` case 72; the record's operand is `m << 16`); otherwise 0.

The record runs with the battle's **lost** record (event 16), which the game fires **before**
the wipe-out (`func_0206f81c` then `func_ov017_021b790c`), so the write decides where the
party wakes. **Two European records carry it**, re-read on the ROM (`dq9re triggers`):

- `triggerD16.bin`, room 8612 at `14.4`, event 16: `if 0xc(14) then 0x68(1) 0xb4(14,
  151322624)` — the action's first operand is the battle **14** and the second's high half is
  **2309** (`151322624 = 2309 << 16`), Upover's church;
- `triggerS07.bin`, room 5704 at `14.6`, event 16: `if 0xc(16) then 0x68(3) 0xc5(119)
  0xb4(16, 373555200)` — battle **16**, map **5700** (`373555200 = 5700 << 16`), the Gortress
  exterior.

The wiki *Travel* gives the same two (its "record 14/16" is the battle number here, not an
index).

**Not modelled.** `crates/dq9-core/src/trigger/action.rs` has **no `0xb4` arm**: the action
falls into the `_ => {}` of the immediate match, so the trigger neither writes anything nor
stops — unlike `Request::Other`, it is not even reported. The application's
`battle::Request` has no wake-map field, and `App::wipe_out` always uses `App::revival_map`.
The exact change needed, when the trigger crate is open:

1. `trigger/action.rs`: an arm for `0xb4` pushing
   `Request::SetBattleRevivalMap { battle: op.arg, map: high(op, 0) }` (`op.arg` is the
   record's first operand, `m` the parameter's high half, as action `0xe6` reads its own);
2. the application applies that request to the running battle's resolved request (a
   `wake_map: Option<u16>` beside its number) as `field.battle_ended` returns the lost
   record's events, **before** `wipe_out`;
3. `wipe_out` prefers `wake_map` to `revival_map`.

## The revival map a save carries (v0.3)

`GameState+0x5698` is the map the wipe-out returns to. A new game sets **1106** (Angel
Falls' church); a save made in a church (save bit 0) carries the map it was saved on unless
flag `0x113c` is set, a save with bit 3 carries **109** (Stornway's church); trigger action
208 sets it to its argument, action 179 to its second value with `0x113c` (**EU only:** on no
record), and the battle that opens the postgame sets 109 (wiki *Travel*). The application
holds it in `App::revival_map` and `start_new_game` sets 1106; there is no save writer yet
(v0.3), so the field is documented and nothing more is done here.

## Patty's Party Planning Place — `<LUIDA>`

The party is managed at the Quester's Rest, at Patty's counter. The tag is **`<LUIDA>`, code 5**
of the table at `0x020f0afc` (`<LUIDA>` at `0x020f0aa8`; the table's bytes are read, `docs/re/
party.md`). `func_0206f6cc` case 5 calls `ov_017::021b65e0(?, 0)`, which writes service `0x17`
(mode 0 at `+0x1c`, `ov_017::021b6790`) and queues it; `<LAVIELL>` (code 8) is the same launcher
with mode 1. The dispatcher `ov_017::021b688c` builds overlay 3's tiny party screen object
(`func_ov003_0215f9c0`, whose `+0x464` bits 16-17 are set when the mode is non-zero) and steps
it. The top menu is `bm_lui` window
`0x1E` (`0x1D` drops one row when the party is the Hero alone): the item ids `0xb9` Call Up a
Friend, `0xba` Drop Off a Friend, `0xbb` Part With a Friend and `0xbc` Cancel, which
`ov_003::0216201c` switches on (`0xb4` to `0xbf`). **The visit costs nothing**: no step reads
or writes the purse.

The real line in the European release is **NPC 210 (Patty) of `R01C0`, `210_en.bin` record 2**,
exactly `<LUIDA>\n<TURN=0.00>`; 48 files `R01`…`R04` carry one, `docs/re/party.md` names the
others. NPC 210's records 0 and 1 are her welcome, record 2 the counter.

**The limits, read from the overlay:**

- **The party is four** (`cmp r0, #4` at `0x021621a4`, `0x021628a4`, `0x0216322c` and
  `0x021632f0`). Calling a standby member up with four active is refused (`str_lui` 5/6).
- **The standby list holds `min(n + 8, 12)`** (`func_ov003_02160c58`): `n`
  is the word at `GameState+0x3974`, held to 4 (`if (4 < n) n = 4`), and it is **in the save**
  at `Main+0x2c38` (slot 11456; `func_020a95a4` copies it to `+0xf70`, `Save_Serialize`
  writes it back). The 13 record slots of the `Main` block are a separate hard limit:
  `standby + party ≤ 13`.
- **Dropping off needs a free list place** (`func_ov003_02160c58` returns
  `capacity − standby_count`, `GameState+0x5690` being the standby count; zero → line 69,
  "your list's full already"). The party's records are not in this list, so a full party of
  four does not consume a standby place.
- **A fallen member cannot be left** (`ov_003::02162ba8` tests the status word's bit 0,
  `[obj+0x130] & 1`, → line 12, "does this place look like a morgue?").
- **The moves**: a call-up removes the record from the list and appends it to the party
  (`ov_003::0216253c`); a drop-off appends it to the list and closes the party's ranks
  (`ov_003::02162ba8`). The member's **held items go into the bag** (lines 14 and 86;
  `func_ov017_021b6bb8` ignores the bag add's result, so a full bag loses the rest and the
  member still leaves); the worn equipment stays on the record.
- **The save writes** `7572` (standby count), `7577` (party count), `7573` (the order list)
  and `11456` (the capacity word); the records are `[standby][party]` (`Save_Serialize` copies
  the standby block, then writes each active member), `docs/re/save.md` § "Writing". A move
  copies the **whole record** (character id, seeds, stat cache, spells and per-vocation
  equipment), so the fields the model does not interpret follow the character.

**The port.** `dq9_core::party::Party::{recruit, leave}` implement the moves and their
refusals (`PartyRefusal`); `Party::standby` and `Party::order` carry the save's arrangement,
and `GameState::write_into` writes the counts and the order. The screen is
`crates/dq9-app/src/app/services/partners.rs` (`<LUIDA>` → `ServiceTag::Party`), with the
greeting and answers from `str_lui` and the three rows from `bm_lui`. **Not modelled**:
"Recruit a Friend" (overlay 9's character creation), "Part With a Friend" (a permanent
deletion), the multi-player guest lists and the story's Egg On, and the original's window
layout. The port reads `n` from the save (0 on the demo, so capacity 8) and applies
`min(n + 8, 12)`; a person's name in the standby list is drawn from the record's glyphs
through the font, and the lines' `<TARGET>` is the name the screen opened with (a list index
shifts, the record does not). A standby character the app did not open with prints
`Member N` on its join line: the names the application hands the screen cover the party, and
the screen has no font at the key. **[limit]**

Tests: `party::tests::{a_recruit_appends_and_a_leave_moves_the_member_to_standby,
the_party_limits_and_refusals_are_the_originals}`, `state::tests::
a_save_round_trip_keeps_the_party_counts_and_order`, and the app's
`services::partners::tests` (the real line, the two moves, the party-full and fallen
refusals) and `facility::tests::the_luida_service_opens_pattys_screen_and_calls_a_member_up`.

## Symbols

Names added to `re/symbols.txt` by this batch (each is a function start in
`re/functions.txt`): `Equip_RefusalMask` `0x020dd4d4`, `Item_IsConsumed` `0x020ddb30`,
`Item_ConsumeHeldBattle` `0x020ddb48`, `Item_ConsumeHeld` `0x020ddccc`, `Bag_Add`
`0x0207c388`, `HeldItem_ClearSlot` `0x0208387c`, `Equip_ClearWorn` `0x02052d8c`,
`Field_ApplyAction` `ov_002::021536ec`, `FieldMenu_UseItem` `ov_002::02157634`,
`FieldMenu_ConsumeItem` `ov_002::0215a7b4`, `Church_SetMode` `ov_003::02159174`,
`Church_CureFlow` `ov_003::0215a740`, `Church_QuickLine` `ov_003::0215af9c`; by `j5-bank`:
`Talk_StripServiceTags` `0x0206f560`, `Talk_OpenService` `0x0206f6dc`, `Bank_Update`
`ov_003::02168438`, `Bank_AmountFlow` `ov_003::02168d3c`, `Bank_AdjustPurse` `ov_003::02169938`,
`Bank_AmountWindow` `ov_003::02169eec`, `Bank_StartTask` `ov_003::0217e300` and `Bank_TaskUpdate`
`ov_003::0217e3b8`; by `j5-questers-rest`: `PartyMenu_OccupiedSlots` `ov_003::02160b84`,
`Party_RecordByIndex` `ov_003::02160bd0`, `Party_ListCapacity` `ov_003::02160c58`,
`PartyMenu_TopMenu` `ov_003::0216201c`, `PartyMenu_CallUp` `ov_003::0216253c`,
`PartyMenu_DropOff` `ov_003::02162ba8`, `PartyMenu_Update` `ov_017::021b688c` and
`Patty_StartTask` `ov_017::021b65e0`.

Still proposed:

| address | name | source |
|---|---|---|
| `0x0207ba90` (USA) | `LootManager_CreateContainer` | wiki *Treasure*, read in `src/World/LootableContainer.cpp` |
| `0x021adcb0` (overlay 17) | `Loot_OpenContainer` **[proposed]** | wiki *Treasure*, flags at `0x021ae528`–`0x021ae58c`, lock at `0x021ade84` |
| `0x0218b688` (overlay 17) | `Field_ClearContainerFlags` **[proposed]** | wiki *Treasure*, `0x0218c180` clears 700 from `0x79e` |
| `0x02032370` | already `RandBelow` (`0x02032380`) | `re/symbols.txt`; the draw the tables use |
| `0x0215c924` (overlay 3) | `Inn_Function` **[proposed]** | wiki *Inns-and-Churches*, `func_ov003_0215c924` |
| `0x02158e94` (overlay 3) | `Church_Function` **[proposed]** | wiki *Inns-and-Churches*, `func_ov003_02158e94` |
| `0x021ba998` (overlay 17) | `WipeOut_PriestTask` **[proposed]** | read: builds overlay 3's church, sets mode and voice, steps it |
| `0x0215d0c4` | `QUESTERS_REST_PRICE` **[proposed, data]** | wiki *The Quester's Rest*: the flat 3 |
| `0x020a0a18` | already `Bag_Remove` | `re/symbols.txt`; `Bag::remove` |

The overlay-3 and overlay-17 addresses are the wiki's, and overlays are identical in both
releases (`AGENTS.md`); they are still unconfirmed against `re/functions.txt`.

## Evidence

- Counts over all records: 37 shops, 22 integers each, numbers 0 to 37 but 31; 330 sold item
  ids, all priced; 1,178 item name and price records; 15 inn files × 5 languages; 8 church
  files × 5 languages; 268 treasure members, 847 records, spans 0 to 846.
- Prices: the four ask codes checked on the village shop's 18 items (the let's play's 8 for the
  herb and 150 for the copper sword); the resurrection formula against the wiki's 10, 60, 460
  and 4,910.
- Tests: `facility_rom` (both crates) read every member of the five files above; the chapter 2
  containers' count, kinds and item names; a seeded blue-chest draw inside `randTBox` rank 1;
  an inn stay on a four-member synthetic party at Ivor's; a sale and a purchase at the village
  shop.
- Local evidence (`build/evidence/j4-facilities-core/`, `manifest.json`): `verify.log`
  (`5ee30c6b5177`), the whole `verify.ps1 -RequireRom`; `facility-rom.log` (`e27b6012c817`),
  both `facility_rom` tests; `chapter2-facilities.txt` (`8d7c1878650b`), the tags, the village
  shop's prices, the inns', the churches' and the chapter 2 containers, printed from the ROM by
  `build/facility/chapter2.py`.
- Wipe-out (`build/evidence/j4-wipeout-priest/`, `manifest.json`): `chur-messet.txt`
  (`88aa38556fd9`), the 18 map records and the voice each gives; `voice-table-tests.log`
  (`56014e52bcd0`), the synthetic and real-ROM `VoiceTable` tests; `wipe-out-priest-church-2.log`
  (`6aaf3df7b85e`) and `wipe-out-silent-major-1.log` (`6be13bb4d73a`), the native headless runs
  (map 1106, voice 1 at story major 2 / voice 3 silent at major 1);
  `priest-line-1082-services.log` (`d6d91ed974bc`), `str_ch0` and `str_ch4` line 1082;
  `trigger-180.log` (`ed6830dd9dd4`), the two room records. **No window capture**: `--battle`
  skips the field on a loss and `--new-game` conflicts with `--screenshot`, so the scene cannot
  be reached by the screenshot driver; `priest-line-font.png` (`d5f8626c732d`) is line 1082
  drawn with the game font, not the window.
- Bank (`build/evidence/j5-bank/`, `manifest.json`): `tag-table.txt` (`ce417b1a2870`), the 12 tag
  prefixes read from the ARM9 table; `talk-tags-init_0206f510.c` (`df6dfd85419c`, the record's reset),
  `talk-tags-strip_0206f550.c` (`5b7b07e1bfc8`, the strip) and `talk-tags-dispatch_0206f6cc.c`
  (`e7dfa01e2f29`, the switch), with `talk-tags-dispatch-bl-targets.txt` (`77bb98ab2287`, its `BL`s decoded
  from the ARM9 image: `0x0206f760 → 0x0217e300`) and `talktask-state1-state8.c` (`03dfb3a027f1`, the
  caller's dispatch and state 8); `ov003-bank-start.c` (`0c38dc7487ed`), the task start;
  `bank-literals.txt` (`468d128178a4`), the limits and message numbers of the flow;
  `save-unpack.txt` (`db9f0ff6228a`), the two words' copy; `bank-lines.txt` (`5d96aa230973`), the 48
  talk lines; `str_bank-numbers.txt` (`372ff7fa8566`); the tests `tests-core-bank.log`
  (`0ec2f00f0152`) and `tests-app-bank.log` (`94cb99ca246b`, 18 tests: the bank screen's 16 and the
  talk-level test, the ROM ones driving the real `R01C0` line through a deposit, a withdrawal, the refusals
  and a save round trip); `verify.log` (`e87666cc2fa0`, `verify.ps1 -RequireRom` all green) and `parity.log`
  (`dcf21655992d`, 2/2). The decompiled functions of the screen (`ov_003::02168438`..`02169eec`) were read
  from the corpus, not kept; the amount window's Up/Down direction was not established.
- Patty's counter (`build/evidence/j5-questers-rest/`, `manifest.json`): `tag-and-line.txt`
  (`8b436fcb40b8`), the twelve tag strings of the ARM9 table and the `R01C0` NPC 210 record 2;
  `partners-tests.log` (`1f11afecaa85`), the screen's four tests on the real line; `headless-menu.log`
  (`6571f2b075ca`), the headless open and call-up; `core-party-tests.log` (`b4f415bab994`), the
  limits and moves; `save-round-trip.log` (`04fe38d704e2`), `record-carry.log`
  (`78e1eea0d97e`, the character id and seeds follow a move) and `unequip-move.log`
  (`96dcb0ad4002`, an unequipped word clears on a moved record); `real-save-round-trip.log`
  (`c476d1b8ebe9`, `demo.sav` byte-identical); `verify.log` (`e701449d5489`, all green) and
  `parity.log` (`1f13e8ab66ea`, 2/2).
