# The field's map screen: `minimap.gp2`, `.obg` pictures, `.bmmp` layouts, `obj_minimap`

What the field's top LCD is drawn with (`docs/re/bottom-screen.md` § 2.1): an area plan from
`/data/pack_lv5/minimap.gp2`, the party's dot from cell 5 of `/data/ani/obj_mm.pac`, and the
name strips, as the port draws them, from `/data/ani/obj_minimap.NCER/.NCGR/.NCLR` (no code
path names those loose files § 5). The readers live in `nds_rom::nitro2d` (NCLR/NCGR/NCER) and
`dq9_formats::minimap` (`.obg`, `.bmmp`, `.pac`); `dq9re minimap` prints them.

The formats below are **the DQIX formats wiki's** (`Mini-Map`, `2D-Graphics`, `Pac`,
`Tagged-Data-Table`, read on the European ROM): it is the source of the bytes' meaning, cited
per section. Every count on this page was then measured again on our ROM, by the tests of
`crates/dq9-formats/tests/minimap_rom.rs` and `crates/nds-rom/tests/nitro2d_rom.rs`; where a
measurement disagrees with the wiki it is said so.

The data readers are `dq9_formats::minimap`; the drawing in `dq9_render::map_screen` models
the mode-0 window, modes 1 and 3 (§ 4.3), the backdrop, the area tab (§ 3.2) and the dots' placement, not the whole draw, so it carries
no `port:` marker (`AGENTS.md`: no marker for a function that is only partially modelled). The
code addresses cited are the ones `docs/re/bottom-screen.md` already established — `0x02020b98`
opens the archive, `0x02021578` is the mode-0 loader (`minimap.gp2` + `obj_mm.pac`),
`0x02020aa0` maps the VRAM banks to the sub engine; the scroll is `0x02024518`/`0x02027438`
and the mode choice `0x020dc214` (§ 4.2).

## 1. What the cartridge holds

`cargo dq9re -- minimap` (evidence `counts.txt`):

| file | contents on our ROM |
|---|---|
| `data/pack_lv5/minimap.gp2` | **568 members**: 283 `.bmmp`, 268 `.obg`, 17 others (below) |
| `data/ani/obj_minimap.NCER` | 44 cells, mapping 0, no boxes |
| `data/ani/obj_minimap.NCGR` | 209 four-bit 8×8 characters |
| `data/ani/obj_minimap.NCLR` | 8 stored palettes, 16 colours each, slots 0–7 |
| `data/ani/obj_mm.pac` | 3 members, the three files above (its `.NCER` has 28 cells) |

The archive's other members: `z01` to `z05` as `.bncg`/`.bncl`, `pd_ab_kari.bncg/.bncl/.bnsc`,
`C01M0000.MAP`, `C01M0000.MBK`, `C01M0001.MBK` and `shipMPos.bin`. Only the `.bmmp`/`.obg` are
read here; the `z` sets and `pd_ab_*` are [unknown].

Over the whole cartridge (**501 Nitro 2D files**, `cargo` test `every_nitro_2d_file_parses`):

| kind | count | reach |
|---|---|---|
| `NCLR` | 139 | 3 loose (`data/ani/obj_minimap`, `tmap_field_obj`, `tmap_ufix_obj`), 136 in packs and GPC2 members |
| `NCGR` | 224 | 3 loose, 221 in packs and GPC2 members |
| `NCER` | 138 | 3 loose, 135 in packs and GPC2 members |

All 501 have a 16-byte header, a file-size word equal to the file, and blocks that end exactly
at it; the version is `0x0100` for palettes and cells and `0x0101` for characters on every
one. That is the wiki's evidence, re-measured.

**`.pac` on our ROM: 501 files are named `.pac`, not 468.** 33 of them are NARCs (head
`NARC`; `data/ani/bgii20/*.pac` and `bglii*`, `data/event_lv5/inevent.pac`,
`data/menu/bg_lv5.pac`, `data/scenario/flditem.pac`, `data/tmap/param.pac`…), 5 are
`tdata_<lang>` (`data/tmap/tdata.gp2`) and **463 are packs** — the wiki's 468 is our 501 minus
the 33 NARC-named files, and its 463 packs match exactly. Pack reader test:
`every_pac_parses_except_the_tdata_files`.

Two packs carry **Shift-JIS names** (`data/ani/bg_qm.pac` starts `qt\x82\x8c_01.bncg`,
`data/menu/bg_lv5.pac` `\x82\x8c\x82\x965.bncg`): names are bytes up to the NUL, mapped one
character per byte when not UTF-8.

The seven effect packs' end marker is a head whose **data size** and **step** are
`0xFFFFFFFF` while the head-size word stays `0x50` (`data/effect/ev001_kenhikari.pac`, 14,080
bytes, five entries). The wiki says "size and step"; the head size is not `0xFFFFFFFF`.
Rejecting exactly that marker is what the reader does; a step that is not the head plus the
data rounded up to sixteen is an error.

## 2. `.obg` — a picture

Eight-byte head, sixteen BGR555 colours, `tile count` tiles of 32 bytes, then a `u16` per cell
(row by row). Measured on all 268:

- **`40 + 32 × tiles + 2 × width × height` bytes, 268 of 268** (enforced by `Picture::parse`;
  the village's `M01M0001` is 35×19 cells, 659 tiles, 22,458 bytes; the field's `F01M0001`
  32×28, 822 tiles, 28,136).
- 97,930 tiles and **135,168 cells** over the 268 pictures; no cell names a tile past the
  count and none sets a bit above bit 9, so no flip and no palette bit is in use (rejecting
  them is the parser's rule; this ROM never triggers it).
- The eight-byte head is `(width, height, unknown_02, unknown_03, u32 tile count)` — what
  `0x0203bb4c` (`func_0203bb3c`) copies into its layer record (`memcpy(layer, file, 8)`), the loader
  of all three `.obg` sites (`0x02020fd4` the backdrop, `0x02021108` the pictures, `0x020227ec`
  another loader; no overlay calls it). **`unknown_02` is the depth selector**: byte 2 of the
  record picks 0 → sixteen colours (`0x20` palette bytes, `0x20`-byte tiles at `+0x28`) or 1 →
  256 colours (`0x200`, `0x40` bytes at `+0x208`); it is 0 on all 268 files. **`unknown_06` is the
  high half of the tile count**, which the loader reads as a 32-bit word at `+4`; 0 on all 268.
  **`unknown_03` is never read**: no map-screen function loads byte 3 of the layer record
  (`+0x7b` in the screen object, `+0xb` in a picture entry), and the blit (`0x0203b8bc`) takes
  the width, height and tile base only. A scan of the ARM9 for byte loads at offsets 3, `0xb`
  and `0x7b` between `0x0201f000..0x02028000` (the map screen) and `0x0203b600..0x0203bd00` (the
  layer code) finds one unrelated list copy (`0x0201f138`); halfword loads at 2, `0xa`, `0x7a`
  there are I/O register reads, stack locals, a container list and a post-indexed copy. The values — 137 on 117
  files, 247 on 132, 0 on six, and 124, 131, 132, 136, 138, 180, 181, 182 on 13 more — follow neither the name's prefix nor the size, so
  the byte is **padding the converter left**, [hypothesis]; the port keeps it as stored.
- A pixel is a nibble, the **low nibble on the left** (the DS's own order for sixteen-colour
  characters). Drawn that way the village's `INN` sign reads correctly — the wiki's check.
- **Colour 0 is clear — INFERRED.** It is the DS's rule for a sixteen-colour background; here
  it occurs only outside the village's torn paper edge: **5,735 transparent pixels of 280×152**,
  and none on the field's picture, whose paper fills its rectangle (re-measured by
  `a_picture_decodes_to_rgba`). Nothing in the data proves the engine draws index 0 as clear
  rather than as its stored colour; the count is what is established.

Besides the maps, the archive holds the screen's other `.obg` pieces: `minimapbg` and
`minimapbg2`–`4` (8×8 cells of paper, `minimapbg4` one cell) and `marker0`–`4` (one 8×8 tile
each, the five coloured dots), plus the `name*` members — the wiki's list, all present on our
ROM (`cargo dq9re -- gp2 data/pack_lv5/minimap.gp2`). Only the backdrops are ever loaded:
`marker0`–`4` are named by no layout and by no string of the ARM9 or its overlays (§ 3.1).

The decode (`Picture::image`) gives RGBA8 rows, transparent for index 0; `dq9re minimap M01
--out …` writes it as a PNG (`M01M0001.png`, 280×152, 36,593 bytes: Stornway's plan with the
road along the bottom edge and its torn paper margin).

## 3. `.bmmp` — which picture, at what scale, with what marks

A tag-record table (`docs/re/table.md`), read through `Table`. The tags we use, counted over
the 283 layouts (files / records):

| tag | on | values | read as |
|---|---|---|---|
| `0x64` | 283 / 283 | two integers on 282 (`-18, -12` in the village), two floats on `S07M01` (`-15, -12`) | the picture's corner, in tiles |
| `0x66` | 283 / 283 | an integer (0 on all) then a string | the `.obg` name: `M01M0001`, `F01M0001` |
| `0x69` | 283 / 283 | a float on 267, an integer on 16 | the scale, pixels per map unit |
| `0x6a` | 221 / 221 | a string: `minimapbg2` 207, `minimapbg3` 13, `minimapbg4` 1 | the backdrop |
| `0x6b` | 282 / 359 | integers | the map ids the picture is drawn for |
| `0x6c` | 91 / 273 | two floats then integers | a mark and the maps it stands for |
| `0x70` | 268 / 268 | `(integer, string)` pairs, **520 pairs** | map codes by id |
| `0x65`, `0x67`, `0x68` | 283 / 283 each | 1, 1, and four 0s | [unknown] |
| `0x6d` | 78 / 78 | one integer | [unknown] |
| `0x6e`, `0x6f` | 1 / 1 each (`D01M01`) | `(0, "D01M0101_MG", 1)` and `0, 0, 104, 53, 130, 62` | [unknown] |

- The scale's integers are 4 on thirteen `C02`/`C04` layouts, `D17M04`, `M05`, and 1 on `O00`;
  the scales seen are 3.2 (village), 1 (field), 2 (the pass), 4, 8, 2.67, 0.67.
- **244 of the 268 pictures are named by a layout**, 283 of 283 layouts name a picture that
  exists in the archive. Names are the base name plus `.obg` (`0x66` stores the base name).
- **A mark record holds no marker index.** Its two floats are the position and **every integer
  is a map id**: the 273 records over 91 layouts carry 889 ids, and all 889 resolve in
  `data/map/maplist9.bin` (`a_mark_names_maps_and_no_layout_names_a_marker` in
  `minimap_rom.rs`). `M01`'s nine records name the ten rooms 1101–1110, two of them a house and
  the floor above it, and the field's 20001 (`F01`) — never the layout's own id 1100, and no
  value names one of the five `marker0`–`marker4` tiles (§ 3.1).
- `0x66` also carries the picture's short name inside `M01M0001_MG`-style members in
  `D01M01`'s extra `0x6e` record; not reused.

`F07`, `H07`, `M05` and `M12` begin with the word **16**, which the wiki flags as looking
like an empty LZ77 stream and as "not empty". It is their **record count**: each has exactly
16 records, with 5 strings (`F07`, `H07`) or 9 (`M05`, `M12`), and the table reader reads them
like the other 279. The wiki's alternative ("the table header's own size") is falsified: the
stream ends at the declared string table and the count of records is 16.

### 3.1 What the game does with a mark — no marker glyph

The `.bmmp` reader's consumer is `0x02020c28` (`func_02020c18`): it runs the file through the
generic table reader with the handler table at `0x020ef510` — 12 `(tag, function)` pairs:
`0x64`→`0x0201f4dc`, `0x65`→`0x0201f510`, `0x66`→`0x0201f538`, `0x67`→`0x0201f590`,
`0x68`→`0x0201f5b8`, `0x69`→`0x0201f610`, `0x6a`→`0x0201f644`, `0x6b`→`0x0201f670`,
`0x6c`→`0x0201f738`, `0x6d`→`0x0201f854`, `0x6e`→`0x0201f874`, `0x6f`→`0x0201f8a4`,
`0x70`→`0x0201f8e0`. These are EU addresses (the corpus's headers); its `func_*` names use the
USA ones, `0x10` lower (`AGENTS.md`).
Tag `0x6c` is `0x0201f738` (`func_0201f728`): it appends a 20-byte record to the map-screen
object's list at `+0x754` — kind 1, a rank byte (1, then the previous record's rank + 1), the
`u16` map ids, the two positions converted to fx32 (×4096 by `uRam0201f850`), and a next
pointer. Nothing in the record can name a tile. Tag `0x6b` feeds the same list with kind 0
(the maps the picture is drawn for, no position), so the readers below see both kinds; only a
kind-1 record carries a position.

Four functions read that list, and none of them draws a marker tile:

| function (EU) | use of the mark list |
|---|---|
| `0x020211c0` (`func_020211b0`) | keeps the `shipMPos.bin` entries whose id is in the list, as `(id, byte, x, y)` at `+0xaa2`; `0x020213a4` (`func_02021394`) looks one up by `(id, map id & 0xff)` |
| `0x02026bec` (`func_02026bdc`) | for each of the four party objects, matches its map position id (`GetField06`) against the list; a hit sets the object's on-map bit 8, and a **kind-1** record also sets bit `0x10` and copies the mark's position (`0x02053f4c`) and rank (`0x02053f6c`) |
| `0x020236ec` (`func_020236dc`) | after the four party entries, if the **current room's id** is in the list and flag `0x2b` is set, appends one icon positioned from `0x020213a4` (a `shipMPos.bin` entry looked up by the room id and the map id's low byte), 5th argument `0x74`, palette 7 |
| `0x02026790` (`func_02026780`) | places the room's lootable containers at a kind-1 mark of that room id, offset by the mark's position (`/4096`) |

So the marks are **map metadata**: they attach the party's dots to doors, put the ship/harbour
icon and the containers on the picture, and never stand for a tile. Two readers do place a
sprite at a **kind-1 mark's own x/z**: `0x02026bec` copies that position onto the party object
(bits `0x10`), which `0x020236dc` passes to the dot drawn by `0x02024528`; `0x02026790` adds
each container's local offset to it. A mark is therefore drawn *through* those sprites — the
party's dot on a door, the room's container — never as its own glyph. Its rank byte orders the
entries and indexes a pixel-offset table in the draw (`iRam02024d50`/`iRam02024d54`), not a
tile; nothing writes a BG tilemap from a mark. The field screen names only
two `.obg` members: the picture (`0x66` → `0x02027804`, `func_020277f4`) and the backdrop (`0x6a` stores
the name at `+0x548`; `0x02021588`, `func_02021578`, formats `%s.obg`). **0 of 283 layouts name a `marker` picture**
(`a_mark_names_maps_and_no_layout_names_a_marker`), and neither the ARM9 nor any of its 35
overlays holds the string `marker`, so `marker0`–`marker4` are never loaded by this screen (or
any module's string path). Their role (another screen, or dead art) stays **[unknown]**.

What the mode-0 per-frame draw `0x020235d8` (`func_020235c8`) does draw over the picture, in
order: `0x02024010` (`func_02024000`, the leader's two 8×8 marks, arguments `0x40`/`0x41`),
`0x0202428c` (`func_0202427c`, the area tab, § 3.2), `0x02026ecc`
(`func_02026ebc`, OBJ mode flags), `0x02024528` (`func_02024518`: the party dots and the ring,
then `0x02023b6c`/`0x02023d94` for the containers and rings), and `0x02027110`
(`func_02027100`, the four name strips). The party dot is a record `0x020236ec`
(`func_020236dc`) fills per party entry and `0x02024518` draws through the one `DrawMetatile`
call `0x0202757c` (`func_0202756c`): **cell 5**, **OAM start `0x58 + party slot`**, **palette
bank `4 + party slot`** — § 5.1 has the disassembly. Its fifth argument, `0x02039884`'s
(`func_02039874`) result `+ 0x58`, is that OAM start, not a cell: the function is the character
byte `+0x1c9`, which `ov_017::02190884` sets to the **party slot** through `0x0203987c`
(`func_0203986c`). The dot therefore follows the party order, not a place on the map, and not a
`.bmmp` mark. When `(**object+0x130 & 1)` (the bit `ov_017::02190884` splits guests on) the
record's cell and palette both become 6 (§ 5.1).

### 3.2 The area tab (`j5-map-tab`)

The plate at the screen's top right with the area's name (issue #34). Read from the EU ARM9
(corpus names are USA, `0x10` lower); `dq9_render::map_screen::tab` and `Content::with_area_tab`, which the app's map screen uses.

**Draw.** `0x0202428c` (`func_0202427c`, third call of the mode-0 per-frame draw `0x020235d8`)
draws three metatiles of the sprite set `0x02021578` loads from `data/ani/obj_mm.pac`
(`0x02020afc` runs `OBJSpriteSet::LoadFromPAC`, which feeds every member to `LoadNCER`/`LoadNCGR`/
`LoadNCLR`: a metatile is a cell, and the set's metatile array is indexed by cell). Its caller's
arguments to `0x0202757c` (`func_0202756c(set, x, y, cell, oam, flags, palette, alpha, scale_x,
scale_y)`: the 5th is the OAM start, `+0x22` of the metatile, not a cell) are, with `w` the
name's width rounded up to eight and clamped to `0x90` (`+0xbe4`):

| draw | x | y | cell | OAM start | palette |
|---|---|---|---|---|---|
| right cap | `0xf8` | 0 | `0x1a` | `0x53` | 8 |
| body | `0xf8 − w` | 0 | `0x19` | `0x41` | 8 |
| left cap | `0xf0 − w` | 0 | `0x18` | `0x40` | 8 |

Before the body it stores `w / 8` into the metatile's first halfword (`+0x4d0` is slot `0x19`'s
`+0`, the **part count**; `DrawMetatile` loops `for (n = count; n != 0; n--)`), so the body draws
its first `w / 8` parts. It runs only when `+0x5a8` (a name was set), `0x0201b588(map id)` is
false (that function is `id ∈ [40001, 41505]`, the grotto-style ids that take loader 3 and the
floor marks of `0x02024010` instead — the same cells `0x18`-`0x1a`, OAM `0x40`-`0x42`) and the
id is neither 10000 nor 10100 (`0x020243c4`).

**Cells of `obj_mm.NCER`** (28 cells, mapping 0, decoded by the port from the pack's own
members, whose names are `obj_mm.NCER/NCGR/NCLR`): cell `0x18` one 8×16 part at tile 351, cell
`0x19` **18** parts 8×16 at x = 0, 8, … 136 (tiles 353, 355, … 387), cell `0x1a` one part at tile
389; every part names palette 8 and none is affine or flipped. In the pack's `NCGR` (392 tiles)
and `NCLR` (nine stored palettes in slots 0-8, `PCMP` 0..8; palette 8 is `7c1f 10eb 150b 150c
192c 192d 1a5a 0 … 7fff`) they are a brown leather plate with a light double edge on rows 1 and
14 and clear pixels only at the four outer corners (colour 0: tile 351 at (0, 0), 352 at (0, 7),
389 at (7, 0), 390 at (7, 7)). Under the DS's channel conversion (a 5-bit `c` shown as
`(2c << 2) | (2c >> 4)`) the fill colour 3 `0x150c` is (97, 65, 40) and the edge colour 6
`0x1a5a` is (211, 146, 48): exactly the colours measured on `field-church.png`
(`re/bottom-screen.md`), which were not a palette the port had a source for before.

**The name.** `0x02021578` step 1 loads `mapname_<LG>.bin` (`mapname_en.bin` … `_it`, 874 records,
the strings `0x020ef470`/`0x020ef481` name `data/map/mapname.gp2`), parses it with the handler
table `0x020ef4e8` — kinds `0x64`, `0x65` and `0x66` are ignored, **`0x67` is
`(map id, string)`** (`0x0201f960`: the first record whose id equals the current map id keeps its
string) — copies it to `+0xba2` (at most 0x40 bytes) and measures it with `Font_MeasureString(str, 0)`
(`0x020420f8`) into `+0xbe4`. The string is **not the map list's label**: Stornway's church
(id 109) is `Stornway` here and `Stornway / Church` in `maplist9`. `0x0202310c`
(`func_020230fc`) then typesets it into the body's 18 tiles (18 rectangles of 8×16 at x = 8i,
`func_02023064`; pen `(sVar1, 3)`, colour index `0xf`, font 0): `sVar1 = ((w − width) >> 1)` while
the name is at most `0x90` wide, else `−(+0xbe8)`. `0x020275f4` (`func_020275e4`) is the marquee for
the wide case: after 16 field frames it adds one pixel a frame, wraps to `−0x90` once past the
width and stops at 0.

**Font 0 is the small font** (`Font_MeasureString(str, font)` indexes its space-width table with the
second argument; font index 0 is `s7`, `FontId::Small`, `docs/re/font.md`). For the capture's `Stornway` the small font (`s7`) measures **38 px**
→ `w = 40` → plate x 200..256, exactly the capture's 56-pixel tab; the message font would measure 47
→ a plate from 192. With the pen at `(209, 3)` and the font strip's row 0 at the pen's row, the port's
composed tab — plate, name and all — equals the original capture's 56×16 pixels: **895 of 896
identical** after the DS's channel conversion; the one difference is a clear corner pixel, where each
shows its own map picture (evidence below). The app drew a flat plate sized by the message font
before `j5-map-tab`'s second wave; it now draws this one.

**What the port has.** `map_screen::tab::{Tab, area_name}`: `Tab::parse(obj_mm.pac)` decodes the three
cells from the pack's members (an affine or flipped part, an unknown palette or a tile past the
characters is an error); `Tab::place(width)` returns the plate, body and pen; `Tab::image(width)`
the plate without its name; `Content::with_tab(&tab, width)` appends it to the sprite sheet and the
frame draws it first, under the strips and the dots; `Content::with_area_tab(&tab, &names, &font,
map_id)` does the whole of it — no-tab ids (`tab::has_tab`), the `mapname` record, the small-font
width, and the name stamped in white at `TabPlace::label`, clipped to `TabPlace::body`. The app
(`app/draw.rs::load_map_screen`) builds it once per map load from `obj_mm.pac`,
`mapname_en.bin` and `fi_s7`/`fd_s7`, so the name is baked into the sprite sheet (no text pass, no
new `App` or `Presentation` field); `the_map_screen_carries_the_original_area_tab` pins Stornway's
church there (plate x 200..256, pen (209, 3), first sprite of the frame). The marquee is not
modelled (no English name on a drawn map is wider than `0x90`, below). Over the 418 maps whose
layout resolves, **412 have a `mapname` record and none is wider than 142 px** in the English list;
the other six (`O00`, id 10000, and `Z01M99`..`Z05M99`, 41105..41505) are in the no-tab ranges
(`every_drawn_map_has_an_area_name`).

**Not established.** The pen's own font argument (`0x0205b244`, `func_0205b234`, arguments `0xf` and 0)
was not traced; the `s7` glyphs match the capture's pixels, which is what ties it to font 0. Whether the
text pen blends over or clears the tile pixels is not read from the code: the capture shows the
leather under the glyphs, which the port reproduces (glyph pixels set white, nothing else touched).
The marquee on a wide name was read, not seen.

## 4. Where a point falls on the picture

**`pixel = position × scale − corner × 8`**, x across and z down, corner in tiles
(`minimap::axis`, `Layout::pixel`). The wiki infers it from fits; the three examples it states
are re-measured (`the_position_formula_lands_where_the_wiki_says`):

| layout | mark (x, z) | scale | corner | row | picture height |
|---|---|---|---|---|---|
| `M01` (village), the road's mark | −7.16, 16.31 | 3.2 | −18, −12 | **148** (148.19) | 152 |
| `S01M01` (pass), first mark | −18.52, 41.69 | 2 | −10, −13 | **187** (187.38) | 200 |
| `S01M01` (pass), second mark | 14.33, −50.19 | 2 | −10, −13 | **4** (3.62) | 200 |

The last two rows were swapped here, not by the reader: `marks()` returns the file's records in
order, so `(−18.52, 41.69)` lands on 187.38 (→ 187) and `(14.33, −50.19)` on 3.62 (→ 4); each
mark sits nearest its own doorway in `S01M0000.bmbl` (`dq9re doors S01M01`: `F01` at −14.3,
32.5, `F02` at 10.9, −44.2). The reader's test asserts only the sorted set {4, 187}, which is
why the note's pairing survived; `Layout::pixel` and `marks` were right.

**The row is rounded, not truncated**: 3.62 must land on 4, which truncation would put on 3.
The wiki's own table (rows 4 and 187) therefore selects rounding; the other two examples do
not distinguish the two. The scale and corner read from these fits are confirmed by the code:
the `0x69` handler (`0x0201f610`) stores the scale as fx32 and the `0x64` handler
(`0x0201f4dc`) the corner in tiles, and the mode-0 draw projects the leader with
`position × scale` and the corner is blitted as `corner × 8` (§ 4.2).

Marks are in the map's own units, the units of a doorway (`docs/re/map-archive.md`): the
village's nine marks stand within four units of their doorways, eight of nine within three
(wiki's measurement, plausible against the numbers above). The party's field positions are in
the same units (a mark's position is copied onto a party object at a door, § 3.1); the draw
composes them differently — the scroll is `position × scale` *without* the corner, and the
picture's tilemap blit adds `corner × 8` (§ 4.2) — so the net screen mapping is the same
`pixel = position × scale − corner × 8` as a mark's, minus the scroll.

### 4.1 What the port draws (batch `v3-map-screen-details`)

`dq9_render::map_screen` draws the picture and, under it, the backdrop the layout names:

- **Backdrop**: `0x6a`'s name resolved as a member of `minimap.gp2` (the base name, or the
  name plus `.obg`). The three patterns are 8×8 cells of paper — 64×64 pixels, except
  `minimapbg4`, one cell (8×8) — and 221 of the 283 layouts name one. **The original stages it
  on the sub engine's BG1 and fills the 32×24-tile (256×192) screen with it from (0, 0),
  fixed**: `0x02020fc4` (`func_02020fc4`, the load step after the layout's `0x6a` file) loads
  the `.obg` through a `BGLayer` set to engine 1, **BG1** (`func_0203bb3c(..., 1, 1)`) and
  blits its cells in a 32/width × 32/height loop (`func_0203bcb8`, `func_0203b8bc`:
  `func_0203b97c(..., 0x20, 0x18, ...)` for BG1). The pictures go to BG0
  (`func_0203bb3c(..., 1, 0)`) above it. The port repeats the pattern at one texel per pixel
  over the whole screen, from (0, 0). The patterns carry **no colour 0** (minimapbg2: 4,096
  pixels over indices 11–14; minimapbg3 5 indices; minimapbg4 one index), so the whole screen
  is paper wherever no picture cell covers it.
- **Marks**: the 91 layouts' 273 records are decoded and projected with the formula above,
  but not drawn — **because the original draws no marker glyph**: a mark is map metadata (a position for
  the party's map objects, the ship/harbour icon and the room's containers), not a tile, and
  no layout names one of the archive's `marker0`–`marker4` pictures (§ 3.1). Drawing them would
  invent a glyph the engine does not have. `marker0` to `4`, one 8×8 tile each, are blue,
  green, pink, yellow and red in that order (§ 1); their role, and `obj_mappoint.pac`'s, stay
  **[unknown]** — no module names either string.
- **Scrolling**: the picture is panned so the leader's picture pixel sits on the screen's
  (128, 96), with the original's dead zone — § 4.2.

### 4.2 The scroll and its window (`v3-map-scroll`)

Two different fields pick the screen's behaviour, and the note keeps them apart:

- **The loader mode** (`+0x9c1`, which of the five loaders runs) is chosen by `0x020dc214`
  (`func_020dc214`) from its caller's request: 1 → loader 1, 2 → loader 4, and request 0
  through two tests of the current map id (the halfword `func_02012fe4` points at): the range
  test `func_0201b588(id)` — `id ∈ [40001, 41505]`, the constant at `0x0201b5bc` = **40001**,
  `+0x5e0` its other bound — takes loader 3; the ids `0x020dc2c8` = **10000** and
  `0x020dc2c8 + 100` = 10100, the world map, take loader 4; every other id takes loader 0.
  Both constants are read from the image, not assumed (#49;
  `build/evidence/re-map-loader-mode/`: `dispatch-020dc214-and-friends.c`,
  `loader-constants.txt`, `loader-ids.txt`).
- **The field always passes request 0.** Its two entries into the screen call
  `func_020dc2d0(0)`: the screen reload `ov_017::021941fc`, which the field's per-frame update
  `ov_017::0218cbd4` calls (`0x0219438c`), and the map-entry state machine
  `ov_017::0219e384` (`Field_EnterMap`, `0x0219f604`); the instruction before each `BL` is
  `mov r0, #0` (`e3a00000`). `func_020dc2d0` substitutes loader 1 only for a field task of
  kind `0x43` — the treasure-map status flow: its constructor `0x020d8080` is called by
  `ov_004::02164928` alone and its update loads `data/bin/tms_sta.gp2` — or when a **kind-0**
  map carries a grotto (`func_0202c508`); a kind-2 map cannot take the second arm. The one
  other request the field's overlay makes, 3, is `ov_017::021a51a4`'s (loader 4, the world
  map).
  `build/evidence/re-map-loader-mode/call-sites.txt` has every call site and its `r0`.
- **So every kind-2 map takes loader 0.** Chapter 2 (story stage 2.1) runs on ids 100, 1100,
  1102, 1105, 1107, 1109, 1110, 5101, 6401, 7100, 7101, 7105 and 50101 — kinds 2, 1 and 8,
  all outside both special ranges — and so do all 383 kind-2 records: none lies in
  `[40001, 41505]` (that range holds only the 165 kind-6 maps) and none is 10000 or 10100 (the
  two kind-7 `O` world maps); the kind-2 maps at 51101..51111 sit above 41505
  (`build/evidence/re-map-loader-mode/chapter2-maps.txt`).
- **The draw mode** (`+0x14`) is set inside each loader; the mode-0 loader (`0x02021578`)
  derives it from the map record's kind (`+0xc` bits 0–3, `docs/re/maplist.md`): kind 0 → 3,
  kind 7 → 1, every other kind → 0. `M01`, `C01M09` (town kind 2) and `S01M01` (story location
  kind 2) are therefore **draw mode 0** when the mode-0 loader runs, which for them the loader
  bullet above establishes. Maps that take another loader (the world map, the grotto range) are
  not modelled: the port applies the kind mapping to every map, so its kind-7 `O` maps
  (`O00`, id 10000) are drawn by mode 1 although the field loads them through loader 4.

Read from the mode-0 draw `0x02024518` (`func_02024518`) and the sub-BG0 offset writer
`0x02027438` (`func_02027438`):

- **The scroll is the leader's position × the layout's scale, in pixels.** `func_02024518`
  reads `GameState`'s leader object (`GetUnknownGameObject`, `GameState+0x397c`,
  `docs/re/map-archive.md` § doors) — `+0x44` x, `+0x4c` z — multiplies each by the `0x69`
  scale (`+0x38`) in fx32 with the `+0x800` rounding, and stores the result at `+0x44`/`+0x48`
  (pixels). `func_0202445c` seeds `+0x5ac`/`+0x5b0` from the same object at load.
- **The window is centred on it.** The picture's cell `c` is blitted at sub-BG0 tile
  `corner + c − floor(scroll / 8) + (32, 16)` (`func_0203bcb8`), and `func_02027438` writes
  `BG0HOFS = scroll mod 8 + 128` and `BG0VOFS = scroll mod 8 + 32` to `0x04001010` (a 32-bit
  half-word pair). The 8-pixel steps of the tilemap plus the 0–7 remainder give
  **`screen = picture pixel − scroll + (128, 96)`**: with `scroll` equal to the leader's own
  picture pixel, the leader is on the screen's (128, 96). The party dots are drawn at
  `projected pixel − scroll + (124, 92)`, i.e. an 8×8 dot centred on that point.
- **Dead zone.** `func_02024518` moves the stored scroll only when the leader has left a box:
  `|leader − scroll| > 30` pixels horizontally, `leader − scroll > 10` below the anchor or
  `< −20` above it; the scroll then jumps to the edge of the box. At load the scroll equals the
  leader, so the dot starts on the anchor and wanders up to 30 px horizontally (10 below, 20
  above) before the picture follows. There is **no clamp to the picture's edges**: near a map
  border the picture's torn edge moves on screen and the fixed BG1 backdrop fills the rest.
- **Modes 1 and 3** (kinds 7 and 0) do not scroll this way: § 4.3.

The port's `map_screen::follow` / `picture_offset` / `Frame::new(…, Some(scroll))`
(`crates/dq9-render/src/map_screen.rs`) implement the rule; `MapScreenData` (`app/draw.rs`)
keeps its `View` (the scroll for every kind but 0 and 7, § 4.3) across frames. Tests:
`the_scroll_holds_inside_the_dead_zone`, `a_scroll_puts_the_leader_on_the_anchor` and, on the
ROM, `the_scroll_anchors_the_leader_on_two_layouts` (M01 at its road mark → picture top-left
(7, −52); S01M01 at its first mark → (85, −91); a 20-pixel move holds the picture, a 40-pixel
move carries it by 10).

Captures (window, `--layout stacked --screens original`) in `build/evidence/v3-map-scroll/`:
`M01-road.png` (the village plan panned, the fixed paper filling the rest of the screen) and
`S01M01-mark.png` (the pass plan shifted right, paper on its left). The exact top-lefts are
the ROM test's, at the layouts' own marks: (7, −52) and (85, −91).

Captures of the three states are in `build/evidence/v3-map-screen-details/`
(`original-M01.png`, `b319a0f1adbd`: the village, its backdrop outside the torn paper;
`original-S01M01.png`, `72ddf077c467`: the pass; `original-F01M01.png`, `127ab848910c`: a map
without a layout, the placeholder). The port mode is unchanged: `port-m01.png`
(`b6bd79252785`) is byte-identical to the previous batch's reference.

### 4.3 Draw modes 1 and 3 (`j5-map-draw-modes`)

Read from the EU ARM9 (`arm9.bin`, disassembled; the corpus's `func_*` names are USA, `0x10`
lower) and implemented in `dq9_render::map_screen::{Mode, View}` (`map_screen/mode.rs`).

**The mode.** `0x02021578` step 2 (the mode-0 loader) writes `+0x14` from the map record's kind
(`+0xc & 0xf`): 0 → **3**, 7 → **1**, else 0. The grotto loader `0x02021b84` forces 1 and the
tmap loader `0x02021f88` forces 0; the port models the mode-0 loader only
(`Mode::of_kind`). On the 418 maps whose layout resolves: 56 take mode 3 (every `F` plan
of kind 0), 1 mode 1 (`O00`), 361 mode 0 (test `the_kind_layouts_fit_their_draw_modes`).
The per-frame dispatch is `0x020235d8`; the sub-BG0 scroll registers are written every field
frame by `0x02027448` (called from `ov_017::0218b688`), which switches on `+0x14`:
mode 0 `(scroll mod 8 + 0x80, scroll mod 8 + 0x20)`, **mode 1 `(0, 0)`**, **mode 3
`(0, pan mod 8 + 0x20)`** (and modes 2 and 4 their own).

**Mode 1** (`0x02024e88`, kind 7): once, when `+0x55c` is set at load, each `0x68` entry's
picture is blitted at its tile `(+8, +0xc)` — the entry's own x and y, with **no corner and no
scroll** (the `0x68` record is `(?, picture id, x, y)` by `0x02027920`, and every layout's is
four 0s, § 3). The dots are `ffix(position × scale) − 8 × corner` with the sprite 4 up and left,
drawn at that screen position directly. The picture therefore sits at the screen's top-left and
the dots on their picture pixels: what the port already drew for kind 7, except that the
dot's pixel is **truncated toward zero**, not rounded (`ffix` is `0x0200c5fc`: shift of the
magnitude, then negate). `O00` is 256×192, exactly the screen.

**Mode 3** (`0x0202556c`, kind 0). Horizontally it is mode 1: the picture's tile x is the
entry's, `BG0HOFS` 0, dots at `ffix(x × scale) − 8 × corner x`. Vertically the picture's tile
row is `corner z + entry z − tile_row(pan) + 16` and `BG0VOFS = pan mod 8 + 32`, which puts the
picture's top at **`8 × corner z + 96 − pan`** pixels (`pan` = `+0x48`, `ffix(+0x5b0 × scale)`)
and a dot's centre at `ffix(z × scale) − pan + 96` (its sprite at `+0x5c`, 4 up). The blit
clips tile rows outside the 64×32 map (`0x0203b98c`), and the rows that would wrap are never
on screen (`VOFS` 32..39 shows rows 4..28), so the position is the whole effect.

The pan (`+0x5b0`, `fx32` world z) is its own state, with `Z` the leader's z and `P` the pan,
both `ffix(× scale)`; per frame (`pan_step`):

1. `Z − P > 30`: pan += `(Z − P − 30)/scale`; else `P − Z > 55`: pan −= `(P − Z − 55)/scale`
   (`0x02025690`..`0x020256d8`);
2. if the old and the new pan have opposite signs, the pan is 0 (`0x020256e4`);
3. unless `corner row − tile_row(P) + 14 == 0 and P mod 8 == 0` (the **rest**: the 224-px picture
   centred, top at −16, which is every kind-0 layout's corner row −14 at `P = 0`), the pan is
   *set* from the previous frame's `Z − P`: to `Z − 30` if the leader was below the pan, to
   `Z + 55` if above it (`0x02025760`..`0x020257b8`).

Consequence, read from the code and not checked on a DS: **the dead zone `[−55, +30]` holds the
picture only at the rest**; off it the pan tracks the leader every frame, so the leader's dot
sits on screen row 126 (30 below the anchor) or 41 (55 above), and the picture re-centres when the
pan next equals 0 exactly. The load seed `0x0202445c` (`pan_seed`) is 0 for `Z` in `[−55, 30]`,
`z − 30/scale` beyond, and for a leader further north `−z − 55/scale` — positive, the code's
sign (`rsb r0, r0, #0` at `0x020244dc`), which the first `pan_step` replaces
(`a_pan_that_changes_sign_goes_to_zero`). Fixed-point details are kept: the scale is
`ffix(scale × 4096)`, products carry `+0x800`, divisions are `FX_Div` (`0x020c2c04`, `(a << 12) /
b`), `tile_row` is the original's idiom (a negative multiple of 8 is one row lower).

Limits: the follow state is per frame in the original; the app steps `View` in
`draw_map_screen`, once per presented frame, as it did for mode 0's `follow` (the original's own
frame is the 30 Hz field step); positions enter as `f32` and become `fx32` by rounding; the
kind-0 maps' own pan behaviour has not been observed on a DS or melonDS **[unverified]**.
`MapScreenData` (`app/draw.rs`) holds a `View` built from `Mode::of_kind(kind)`; the app test
`the_draw_modes_move_the_map_screen_as_the_original_does` asserts through `map_frame` that `F01`
rests at −16, pans to −86 with the leader at z 100 (dot on row 126), `O00` never moves and `M01`
starts anchored at (7, −52).

Evidence: `build/evidence/j5-map-draw-modes/` — `mode3-F01-rest.png`, `mode3-F01-south.png`,
`mode3-F01-north.png`, `mode1-O00.png`, `mode0-M01.png` (the frames composed on the CPU from the
renderer's own rectangles, test `captures_of_the_modes`, `DQ9_EVIDENCE_DIR`); tests
`the_pan_follows_the_leader_on_the_field_plans`, `mode_1_keeps_the_plan_on_the_screen` and the
`map_screen::mode` unit tests.

## 5. `obj_minimap` and `obj_mm.pac` — the strips and the dots

**The screen loads the pack, not the loose files.** The mode-0 loader `0x02021578` queues
`data/ani/obj_mm.pac` (`0x020ef5a5`, step 0, `QueueLoadFile`) and step 5 hands it to
`OBJSpriteSet::LoadFromPAC` (`0x02020afc`); step 2 resets exactly **`0x1c` = 28** metatile
records at `+0xe8`, one per cell of the pack's `obj_mm.NCER`. Neither the ARM9 nor an overlay
holds the string `obj_minimap`: the loose `data/ani/obj_minimap.NCER/.NCGR/.NCLR` on the
cartridge are referenced by no code path, and their role stays [unknown].

`Ncer::parse` of `data/ani/obj_minimap.NCER` (`the_party_strip_and_the_dots`):

- **44 cells**, one part each, mapping 0 (one tile a number, 32 bytes a number).
- **Cell 2 is the party panel**: one 64×64 square part at (0, 0), tile 8. Its **rows 0 to 15**
  are the 64×16 name strip drawn under the map at y = 176 (`minimap::party_strip` returns
  `(0, 0, 64, 16)`; the panel's own box is 64×64).
- **Cells 3 to 7 are the five dots**: one 8×8 part each, palette slot 4, tiles `0x48` to
  `0x4c` (blue, green, pink, yellow, red in the wiki's order).
- Cells 0 and 1 are 16×8 parts at x = 496 — **−16 read as signed**, centred on the cell's
  origin; that is the case the wiki uses for its INFERRED sign, and reading them unsigned
  would place them 496 pixels to the right, outside every picture. Supporting, not proof.
- The `.NCGR` holds 209 tiles (the panel's 64 tiles start at 8 and the dots follow at `0x48`),
  the `.NCLR` eight 16-colour palettes in slots 0–7 (`PCMP` count 8, `0xBEEF`, list at 8).

The pack's own set (392 tiles, 28 cells, nine palettes) differs: cells 0–4 are 64×64 panels
(tiles 0, 64, 128, 192, 256, palette 0), **cell 5 is the party dot** (one 8×8 part, tile 320,
palette slot 4), cell 6 a 16×16 part (tiles 321–324, palette 6), cell 7 a second 8×8 dot
(tile 325, palette 4), cells 9 and 11 the affine 32×8 parts, cells 13–23 the digits `0`–`9`,
cells 24–26 the area tab's three cells and cell 27 an 8×8 part in palette 7. Its palettes 0–3
are identical (a blue plate), which is what makes the dot's bank the only colour carrier
(§ 5.1).

What a cell's own `u16` attribute means stays [unknown] (5, 23, 3, 9 and 6 occur here); the
panel's attribute is 23.

### 5.1 The party dot's cell and palette bank (`j5-map-dots`)

Read from the EU ARM9 (`scripts/ghidra-query.ps1 disasm`, evidence
`build/evidence/j5-map-dots/dot-record.txt` (`b37471a9d9fb`)). `0x020236ec` (`func_020236dc`) builds one 0x18-byte
record per party entry; its fields at the draw are:

| record byte | value | the `0x0202757c` argument |
|---|---|---|
| `+0xc` | **5** (`mov r0,#0x5; strb r0,[r10,#0xc]`) | 4th: the cell / metatile index |
| `+0xd` | **`(i8)object+4 + 4`** (`ldrsh r2,[r9,#0x4]; add r2,r2,#4; strb r2,[r10,#0xd]`) | 7th: the palette bank |
| `+0xe` | **`0x58 + party slot`** (`0x02039874`'s byte `+0x1c9`, `+0x58`) | 5th: the OAM start |
| `+0xf` | `0xff` | 8th: alpha |

`0x02024518` passes them at `0x02024cc0` (`ldrb r3,[r9,#0xc]` into `r3`; `[r9,#0xe]`,
`[r9,#0xd]` onto the stack) to `0x0202757c`, whose body uses the 4th argument as
`object+0xe8 + cell*0x28` (a metatile record), the 5th as the record's OAM start (`+0x22`) and
the 7th as the OAM palette bits 12–15 (`SetMetatilePalette`, only below `0xf`). When
`(**object+0x130 & 1)` — the bit `ov_017::02190884` splits guests from members on — both the
cell and the palette are overwritten with **6** (`movne r0,#0x6; strbne r0,[r10,#0xc];
strbne r0,[r10,#0xd]`).

`object+4` is the object's **slot in GameState's object table**: `0x0200fd38` writes
`*(u16*)(object+4) = index` as it registers each placed object, and `0x020236dc` looks the
member's field object up by the party index itself (`0x0200ff1c(object table, slot)`), so the
palette bank is `4 + party slot`. The dot is therefore **cell 5, tile 320, one 8×8 part, OAM
start `0x58 + slot`, palette bank `4 + slot`** for slots 0–3, one colour per member, whatever
their positions.

**The colour is the character's, not the file's.** The pack's banks 4–7 hold, at the dot's fill
index (3): blue `0x73ad e7`-style `(115, 189, 231)` for slots 0, 1 and 2 and black for slot 3.
A capture of the game with a full party (`build/evidence/j4-bottom-screen-re/field-church.png`,
the Stornway church map) shows the four dots as pink `(251, 121, 186)`, green `(16, 170, 89)`,
blue `(24, 97, 195)` and cyan `(56, 186, 235)` (`build/evidence/j5-map-dots/capture-dots.txt`, `6800f9a2163e`).
None is a palette entry of the pack or of `obj_minimap`, so the original writes the member's
colour into the bank before the draw; **where it takes it from is [unknown]** — searched
`0x020236ec`/`0x02024518` (no palette write), the OBJ palette mappings of the mode-0 loader
(`0x02021578`, `0x02020aa0`), `Character_PaletteOp` (`ov_017::0218f968`, a TEX0 model tint, not
the sprite palette), and every `0x0500_0200`-range write of `arm9.bin` and the overlays (none).
The four name strips take their colour the same way (`0x02027100` draws cell `slot+1` with
palette `slot`; the pack's banks 0–3 are all blue while the capture's four strips differ).

**What the port has (`app-map-dots-pack`, #66).** `dq9_formats::minimap::SpriteSet` types the
rule (cell, part, bank and OAM per slot; `the_party_dot_is_cell_5_with_palette_4_plus_slot`, on
the ROM). The renderer (`map_screen`, § 4.1) now draws that rule's art: `map_screen::content`
takes the pack (`data/ani/obj_mm.pac`, the bytes the area tab already reads), cuts its cell 5
(one 8×8 part, tile 320) and blits it for every slot. The colours are still the **stand-in**:
the same 6-pixel circle (12 rim and 12 fill pixels; the test pins the drawn mask to the pack's
art) painted with the rim and fill the loose `obj_minimap` dot cell of that slot shows in its
own palette, which is what the screen drew before this change. They are a **[hypothesis]**: the
four name strips and the dots still take their colour from a writer the port has not found, so
the pack's stored banks `4 + slot` (blue, blue, blue and black at the fill index) are never
drawn. The stand-in is the app's to replace once the character-colour source is read; the
renderer carries the pack's art, not its banks.

## 6. INFERRED, confirmed, and open

- **Confirmed on our ROM** (previously measured on the wiki's copy): **every one of the
  889 mark ids is a `maplist9.bin` record** (273 marks over 91 layouts) and no layout names a
  `marker` picture (§ 3.1); file framing and block
  extents of 501 Nitro 2D files; palette depth 3, `0xBEEF`, colours filling the `PCMP` count
  (139 files; 120 with a `PCMP`, 19 without); NCGR depth 3, no width/height, characters at
  `0x18`; NCER cells at `0x18`, no boxes, `CEBK+0x0c..0x14` zero; tile numbers at
  `32 << mapping` bytes (the panel at tile 8 with 64 tiles, the dots at `0x48`); `.obg` size
  formula on 268; no cell past the count, no bit above 9; nibble order; the three formula
  examples; the strip and the dots; **the mode-0 scroll** (leader × scale, rounded; the
  picture at `pixel − scroll + (128, 96)`, dots at `pixel − scroll + (124, 92)`; the 30/10/20
  dead zone, § 4.2) and **the backdrop's fixed BG1 fill** of the screen (§ 4.1).
- **Confirmed here (`j5-map-dots`)**: the screen's sprite set is **`data/ani/obj_mm.pac`**, not
  the loose `obj_minimap` files (the mode-0 loader's step 0 and 5; no `obj_minimap` string in
  the ARM9 or the 35 overlays); the party dot is **cell 5** (tile 320, one 8×8 part) drawn with
  the OAM start **`0x58 + slot`** and the palette bank **`4 + slot`**, the 0x58 argument being
  the OAM start and not a cell, and cell/palette 6 when `(**object+0x130 & 1)` (§ 5.1).
- **INFERRED, unchanged**: a part's position is signed (nine bits of x, eight of y) — our
  positive case justifies it, an independent proof is missing; colour 0 is clear (the count is
  established, the engine's treatment is the DS rule); scale in pixels per unit and corner in
  tiles.
- **Corrected here**: **a `.bmmp` mark names maps and is not drawn** — no record carries a
  marker index (889 ids, every one a map-list record) and no layout names a `marker` picture,
  so the five marker tiles are not this screen's art (§ 3.1, § 4.1); the pass's mark at
  (14.33, −50.19) lands on row 4 only if the pixel row is rounded (§ 4's table had the two
  pass rows swapped);
  the `.pac` end marker of the effect packs carries `0xFFFFFFFF` in the data-size and step
  words (head size stays `0x50`); `.pac` names can be Shift-JIS; 33 `.pac` files are NARCs, so
  the wiki's 468 is 501 not 468; the "16" first word of four `.bmmp` files is their record
  count.
- **[unknown]**: `0x65`/`0x67`/`0x68`/`0x6d`, `0x6e`/`0x6f` on `D01M01`, `0x66`'s first
  value, `CEBK`'s `unknown_0x10` and a cell's attribute, the `z` sets
  and `pd_ab_*`, which of the five
  markers a `.bmmp` mark takes (§ 3, § 4.1), `obj_mappoint.pac`'s role, where the game takes the
  character colour it writes into the dot's palette bank `4 + slot` (and the strip's `slot`)
  (§ 5.1: the pack's banks are not those colours and no palette write was found), and the same
  for the loose `obj_minimap` files, which no code path names. `.obg`'s `unknown_03` is read
  by nothing (§ 2) and the area tab is read (§ 3.2); the tab's font argument and the marquee
  remain.

## 7. Tools

- `cargo dq9re -- minimap` prints the counts above.
- `cargo dq9re -- minimap M01` prints `M01.bmmp`: picture, scale, corner, backdrop, maps,
  the nine marks (position, pixel, map codes) and the party strip. `M01M01` resolves through
  the layout's `0x70` codes to the same layout.
- `cargo dq9re -- minimap M01 --out build/…/M01M0001.png` writes the decoded picture.

## Evidence

`build/evidence/j5-map-tab/` (the area tab, manifest `manifest.json`):

- `decomp.txt` (`deac38520fac`): `scripts/decomp-find.ps1` on `0x0202428c` (the tab draw),
  `0x0202310c` (the name typeset), `0x020275f4` (the marquee), `0x0201f960` (the name handler),
  `0x0203bb4c` (the `.obg` loader), `0x0201b588`, `0x0202757c`, `0x020420f8`, `0x02020afc` and
  `0x02021588`.
- `pools.txt` (`ef7d23c1633b`): the literal pools and tables read from `arm9.bin` (the archive and
  file names, the `0x020ef4e8` handler table, the `[40001, 41505]` range), the byte-load scan for
  `.obg` byte 3, its value counts over the 268 members, and cells `0x18`-`0x1a` with palette 8.
- `tab-compare.txt` (`ab1377093228`), `tab-compare.png` (`d905018e5762`: the original capture
  above, the port below, ×6): 895 of 896 pixels identical to `field-church.png`
  (`9fcd2ead5d31`); `tab-plate-Stornway.png` (`55ea7a90c072`) and `tab-C01M09.png`
  (`f566b374b951`, the composed map screen of Stornway's church) are the port's captures
  (`capture_of_the_area_tab`, `DQ9_EVIDENCE_DIR`; `with_area_tab`, the plate the app draws).
- `tests.txt` (`dbfbab5ebf9c`): `dq9-formats` minimap, `dq9-render` map_screen unit tests and
  `map_screen_rom` (12, with `the_area_tab_decodes_from_the_pack`,
  `the_area_name_sizes_the_tab_like_the_capture`, `the_named_tab_is_the_plate_with_the_name_in_it`
  and `every_drawn_map_has_an_area_name`) and the app's `the_map_screen_carries_the_original_area_tab`.
- `verify.log` (`eceb468fe80c`): `verify.ps1 -RequireRom`, all five steps ok;
  `parity.log` (`22fa0b42dbac`): `parity.ps1`, 2 references, 2 ok.

`build/evidence/v3-map-screen-data/` (manifest `manifest.json`):

- `counts.txt` (`372c0ffc21b5`): `cargo dq9re -- minimap`.
- `M01.txt` (`3048d9e7e1d9`): `cargo dq9re -- minimap M01`.
- `M01M0001.png` (`c75bfb0c1e99`): the village's picture, 280×152.
- `tests.txt` (`f59158135276`): the four test runs (nitro2d, nitro2d_rom, minimap, minimap_rom).
- `verify.log` (`5aa906f145b8`): `verify.ps1 -RequireRom`, all five steps ok.

`build/evidence/v3-map-marks/` (the mark rule, manifest `manifest.json`):

- `decomp.txt` (`3a534d4281d7`): `scripts/decomp-find.ps1` on the 14 functions of § 3.1 — the
  `.bmmp` consumer, the four mark-list readers, the mode-0 loader and the map-screen draws.
- `handlers.txt` (`a2061f0fbf86`): the handler table at `0x020ef510` (tag → EU address), the
  loader's strings, and the scan of `arm9.bin` and all 35 overlays for `marker` and
  `obj_mappoint` (0 hits).
- `M01.txt` (`2f1196bc44b5`): `dq9re minimap M01`, the nine marks and their room/field ids.
- `archive-members.txt` (`12a0ecae17cd`): `dq9re gp2 data/pack_lv5/minimap.gp2`; the five
  `marker0`–`4.obg` members are there, named by no layout.
- `tests.txt` (`c72570504c5e`): `minimap_rom` (7), `map_screen_rom` (2) and `shaders` (3).
- `verify.log` (`89f80b808d43`): `verify.ps1 -RequireRom`, all five steps ok.
- `parity.log` (`7dee80cdb3c3`): `parity.ps1`, 2 references, 2 ok — the batch changes no game
  state (docs, a doc comment and a test), so no checkpoint can move.

`build/evidence/v3-map-screen-details/` (previous batch, manifest `manifest.json`):

- `backdrops.txt` (`db3f23c110a2`): `dq9re minimap` of `M01`, `S01M01` and `F01` — the
  backdrop names and the mark records.
- `obg-members.txt` (`9538d3e5c321`): the `.obg` members `minimapbg*` and `marker0`-`4` in
  `minimap.gp2`, with their stored and decompressed sizes.
- `original-M01.png` (`b319a0f1adbd`), `original-S01M01.png` (`72ddf077c467`),
  `original-F01M01.png` (`127ab848910c`): window captures in `original` mode (`--map <code>
  --save … --layout stacked --screens original`, client area 1024×768).
- `port-m01.png` (`b6bd79252785`): the headless `--screens port` reference, byte-identical to
  `v3-map-screen-draw`'s.
- `sweep.txt` (`b25081e83a2a`): `map_screen_rom` — 283 layouts resolve, 221 with a backdrop,
  418 of the map list's 1,010 maps draw, 592 named fallbacks.
- `verify.log` (`79d28a45393c`): `verify.ps1 -RequireRom`, all five steps ok.

`build/evidence/v3-map-scroll/` (the scroll and the backdrop, manifest `manifest.json`):

- `decomp.txt` (`829bf4117d09`): the corpus's `func_02027438` (the BG0HOFS/VOFS writer),
  `func_02024518` (the mode-0 draw and its dead zone), `func_0202445c` (the load seed and the
  mode-3 clamp), `func_02020fc4` (the backdrop fill) and `func_020dc214` (the mode choice).
- `bg0-offset.txt` (`841311f0d2cc`): the ARM disassembly at `0x02027448` (the `scroll mod 8`
  math and the `str` to `0x04001010`, constants `0x80`/`0x20`), `0x0203bb4c` (the `BGLayer`
  engine/index pair) and `0x0203bcc8` (the tilemap blit).
- `layouts.txt` (`530d2a99416e`): `dq9re minimap M01` and `S01M01` (scale, corner, backdrop,
  picture size), the two layouts the rule is tested on.
- `M01-road.png` (`614246f5be32`), `S01M01-mark.png` (`eb3b61ad5ee5`): window captures,
  `--layout stacked --screens original`; the village plan panned with the fixed paper filling
  the rest of the screen, the pass plan shifted right with paper on its left.
- `tests.txt` (`7c33ca9f3da5`): the 13 `dq9-render` unit tests, the 3 `map_screen_rom` tests
  (`the_scroll_anchors_the_leader_on_two_layouts`) and the kind → draw-mode test.
- `verify.log` (`468f9f13411b`): `verify.ps1 -RequireRom`, all five steps ok.
- `parity.log` (`33a188b62cf4`): `parity.ps1`, 2 references, 2 ok — the top screen is not game
  state, so no checkpoint can move.

`build/evidence/j5-map-dots/` (the dot's cell and palette bank, manifest `manifest.json`):

- `dot-record.txt` (`b37471a9d9fb`): `ghidra-query.ps1 disasm` of `0x020236ec` (the record's
  cell 5, palette `object+4+4`, OAM `0x58+slot`), `0x02024518`'s call to `0x0202757c`,
  `0x0200fd38` (object+4 = its table slot) and `0x02020aec` (the pack's `LoadFromPAC`).
- `dot-cells.txt` (`87c33d64c95e`): `obj_mm.pac`'s 28 cells, cell 5's 8×8 art and, per slot,
  the OAM start, the palette bank and the bank's stored fill colour.
- `capture-dots.txt` (`6800f9a2163e`): the four dot colours sampled in
  `build/evidence/j4-bottom-screen-re/field-church.png` (pink, green, blue, cyan).
- `map-dots.png` (`9a5ed913d48b`): the M01 map screen with a four-member party composed on the
  CPU from the renderer's rectangles (`capture_of_the_party_dots`, `DQ9_EVIDENCE_DIR`); the
  dots are the loose stand-in, so the capture pins the unchanged look.
- `tests.txt` (`5e0840d9e030`), `verify.log` (`eb0a41556ba9`, all five steps ok) and
  `parity.log` (`331227a08b1f`, 2 references, 2 ok).

`build/evidence/app-map-dots-pack/` (the app's dot from the pack, #66, manifest `manifest.json`):

- `map-dots.png` (`9a5ed913d48b`): the M01 map screen with a four-member party composed on the
  CPU from the renderer's rectangles (`capture_of_the_party_dots`); now the pack's cell 5 in the
  loose stand-in colours, and **pixel-identical to `j5-map-dots`'s** capture (`9a5ed913d48b`),
  the mask and the colours being the same.
- `dot-cells.txt` (`87c33d64c95e`): the pack's cell 5 art (tile 320, indices 2 and 3) and the
  bank `4 + slot` fills the sheet does not draw.
- `app-dot-test.log` (`1c821c686fb8`): `cargo test -p dq9-app the_map_screen`, including
  `the_map_screen_draws_the_packs_dot_cell`, which compares the app's four dots to the pack's
  cell 5 for M01.
