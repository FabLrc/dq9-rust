//! The protagonist's body: which parts of `chara_pc.gp2` a character is drawn with
//! (`docs/re/characters.md` § "The hero").
//!
//! A human character is a set of ten worn items (slots h0–h9 of `CharaParts_GetPartNumbers`,
//! USA `func_02072afc`): armour, legwear, face, hair, gloves, footwear, headgear, weapon, shield
//! and accessory. Each item names a model of `data/pack_lv5/chara_pc.gp2` by its id (wiki
//! Character-Parts); faces and hairs are items whose model number comes from the `itemdt_def`
//! record (`func_020de234`). This module resolves a [`HeroLook`] to part names; assembling and
//! animating the parts is `dq9-render`'s job. No I/O.

use std::collections::BTreeMap;

use crate::Table;
use crate::save::Character;
use crate::save::EquipSlot;
use nds_rom::g3d::colour_rgba;
use nds_rom::{Error, Result};

/// Sex of a character (appearance record `+0x14` bit 0: 0 a man, 1 a woman).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sex {
    Man,
    Woman,
}

impl Sex {
    /// The column `ov_009::02185634` keeps this sex's creation choices in (`+0xda3` indexes the
    /// per-sex bytes `+0xda4`..`+0xdaf` two at a time): 0 a man, 1 a woman.
    pub fn index(self) -> usize {
        match self {
            Self::Man => 0,
            Self::Woman => 1,
        }
    }
}

/// What a character wears and looks like, as the save keeps it (`Character` bytes
/// `+352..+373`, `docs/re/save.md`). Items are item ids; `None` is an empty slot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeroLook {
    pub sex: Sex,
    /// Item 9020..=9033.
    pub face_item: u16,
    /// Item 9000..=9013.
    pub hair_item: u16,
    /// Hair colour 0..=9 (low nibble of `+373`): selects the hair texture file.
    pub hair_color: u8,
    /// Skin tone and eye colour (appearance bits; not applied to palettes yet).
    pub skin_tone: u8,
    pub eye_color: u8,
    /// Width and height factors of the body (`+376`, `+378`, 4096 = 1): the object's scale is
    /// `0x10a × factor / 4096` on x and z, and on y for the height (RAM of the hero, melonDS).
    pub build: (u16, u16),
    pub armour: Option<u16>,
    pub legwear: Option<u16>,
    pub gloves: Option<u16>,
    pub footwear: Option<u16>,
    pub headgear: Option<u16>,
    /// The arm-skin item (14000..=14999 of `itemdt_def`) the save keeps at `+374`
    /// (`func_02072afc` reads it as the twelfth halfword of the equipment block): the record
    /// that colours and textures the bare arms when no gloves are worn. `None` is the
    /// original's `< 0`, which falls back to the default arm record 8010.
    pub arms_item: Option<u16>,
}

fn worn(id: u16, first: u16) -> Option<u16> {
    (id / 1000 == first / 1000).then_some(id)
}

impl HeroLook {
    /// The hero a new game starts with: a man (face 9024, hair 9006: the male presets of
    /// `charapreset.bin`) in the Celestrian outfit of the opening, **[hypothesis]**: celestial
    /// suit, stockings and shoes, and the halo (items 13007, 16215, 17120, 12805). The
    /// creation screen's own male default is hair 9000 (`HeroLook::for_sex`): the preset file's
    /// first male entry and overlay 9's default are not the same value.
    pub fn new_game() -> Self {
        Self {
            sex: Sex::Man,
            face_item: 9024,
            hair_item: 9006,
            hair_color: 0,
            skin_tone: 3,
            eye_color: 0,
            build: (0x1000, 0x1000),
            armour: Some(13007),
            legwear: Some(16215),
            gloves: None,
            footwear: Some(17120),
            headgear: Some(12805),
            arms_item: None,
        }
    }

    /// The appearance the creation screen starts from for `sex`: the per-sex defaults of
    /// `ov_009::02185634` (`+0xda4`–`+0xdaf`, one value per sex at `+0xda3`) resolved through
    /// `ov_009::02188b14`'s preset tables (`docs/re/characters.md` § "Character creation").
    /// Both sexes share skin tone 3 and the opening outfit. A man takes face 9024, hair 9000
    /// (the shared table `0…9` at `0x0218a9bc`, preset 0), eye colour 0 and hair colour 0; a
    /// woman takes face 9021, hair 9006 (her override `[6, 0, 1, 2, 3, 4, 5]`), eye colour 5
    /// and hair colour 3.
    pub fn for_sex(sex: Sex) -> Self {
        let defaults = CreationAppearance::default_for(sex);
        Self {
            sex,
            face_item: face_item(sex, defaults.face),
            hair_item: hair_item(sex, defaults.hair),
            hair_color: defaults.hair_color,
            skin_tone: defaults.skin_tone,
            eye_color: defaults.eye_color,
            build: (0x1000, 0x1000),
            armour: Some(13007),
            legwear: Some(16215),
            gloves: None,
            footwear: Some(17120),
            headgear: Some(12805),
            arms_item: None,
        }
    }

    /// The look of a saved character. Slots hold item ids; anything outside a slot's id band
    /// (`0xffff`, 0) is an empty slot.
    pub fn from_character(c: &Character<'_>) -> Self {
        let slot = |s: EquipSlot, first: u16| worn(c.equipment(s), first);
        let bits = c.bytes()[372];
        Self {
            sex: if bits & 1 == 0 { Sex::Man } else { Sex::Woman },
            face_item: c.face_item(),
            hair_item: c.hair_item(),
            hair_color: c.hair_color().min(9),
            skin_tone: c.skin_color(),
            eye_color: c.eye_color(),
            build: c.body(),
            armour: slot(EquipSlot::Torso, 13000),
            legwear: slot(EquipSlot::Legs, 16000),
            gloves: slot(EquipSlot::Arms, 15000),
            footwear: slot(EquipSlot::Feet, 17000),
            headgear: slot(EquipSlot::Head, 12000),
            arms_item: worn(u16::from_le_bytes([c.bytes()[374], c.bytes()[375]]), 14000),
        }
    }
}

/// One appearance page of the creation screen, in the order of the original's pages 3–7
/// (`ov_009`: hair, hair colour, face, skin tone, eye colour).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    /// Page 3 (`ov_009::021868c4`, `+0xdac`): hair style, ten presets → items 9000–9009.
    Hair,
    /// Page 4 (`ov_009::021869d8`, `+0xdae`): hair colour, ten rows of the brows table.
    HairColour,
    /// Page 5 (`ov_009::021866f0`, `+0xda6`): face, ten presets → items 9020–9029.
    Face,
    /// Page 6 (`ov_009::02186aec`, `+0xdaa`): skin tone, eight tones.
    SkinTone,
    /// Page 7 (`ov_009::02186c00`, `+0xda8`): eye colour, eight colours.
    EyeColour,
}

impl Part {
    /// The appearance pages in the original's order.
    pub const ALL: [Part; 5] = [
        Part::Hair,
        Part::HairColour,
        Part::Face,
        Part::SkinTone,
        Part::EyeColour,
    ];

    /// How many options the page's list offers: the length `func_ov009_02188c2c` passes to the
    /// list widget (10 for hair, hair colour and face, 8 for skin tone and eye colour). The
    /// brows table holds ten rows and the skin and eye tables eight, so every option has its
    /// row.
    pub fn options(self) -> u8 {
        match self {
            Self::Hair => HAIR_OPTIONS,
            Self::HairColour => HAIR_COLOUR_OPTIONS,
            Self::Face => FACE_OPTIONS,
            Self::SkinTone => SKIN_TONE_OPTIONS,
            Self::EyeColour => EYE_COLOUR_OPTIONS,
        }
    }

    /// The page's label on the port's screen.
    pub fn label(self) -> &'static str {
        match self {
            Self::Hair => "Hair",
            Self::HairColour => "Hair colour",
            Self::Face => "Face",
            Self::SkinTone => "Skin tone",
            Self::EyeColour => "Eyes",
        }
    }
}

/// Option counts of the appearance pages (`func_ov009_02188c2c`'s list lengths).
pub const FACE_OPTIONS: u8 = 10;
pub const HAIR_OPTIONS: u8 = 10;
pub const HAIR_COLOUR_OPTIONS: u8 = 10;
pub const SKIN_TONE_OPTIONS: u8 = 8;
pub const EYE_COLOUR_OPTIONS: u8 = 8;

/// The shared preset table `ov_009::02188b14` copies before applying its per-sex overrides:
/// ten bytes at `0x0218a9bc` (overlay 9, file offset `0x671c`) holding `00..09`, so preset *n*
/// names item `9000 + n`.
const SHARED_PRESETS: [u8; 10] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9];
/// The male face override (`ov_009::02188b14`, type 5 with `+0xda3` = 0): the first five
/// entries become `[4, 0, 1, 2, 3]`; slots 5–9 keep the shared table.
const MAN_FACE_PRESETS: [u8; 5] = [4, 0, 1, 2, 3];
/// The female face override (type 5, `+0xda3` = 1): the first two entries become `[1, 0]`.
const WOMAN_FACE_PRESETS: [u8; 2] = [1, 0];
/// The female hair override (type 3, `+0xda3` = 1): the first seven entries become
/// `[6, 0, 1, 2, 3, 4, 5]`; slots 7–9 keep the shared table.
const WOMAN_HAIR_PRESETS: [u8; 7] = [6, 0, 1, 2, 3, 4, 5];

/// The defaults `ov_009::02185634` writes into the per-sex bytes `+0xda4`..`+0xdaf` (overlay
/// 9, file offsets `0x1640`–`0x167c`): face preset 0, hair preset 0 and hair colour 0 for both
/// sexes, eye colour 0 for a man and 5 for a woman, skin tone 3 for both.
const DEFAULT_FACE: u8 = 0;
const DEFAULT_HAIR: u8 = 0;
const DEFAULT_SKIN_TONE: u8 = 3;
const DEFAULT_EYE_COLOUR: [u8; 2] = [0, 5];
const DEFAULT_HAIR_COLOUR: [u8; 2] = [0, 3];

/// `overrides` (a prefix of the per-sex table) over [`SHARED_PRESETS`], entry `preset`.
fn preset_value(overrides: &[u8], preset: u8) -> u8 {
    let i = usize::from(preset);
    overrides
        .get(i)
        .or_else(|| SHARED_PRESETS.get(i))
        .copied()
        .unwrap_or(0)
}

/// The face item preset `preset` of `sex` names (`ov_009::02188b14` type 5): the resolved
/// table value plus 9020.
pub fn face_item(sex: Sex, preset: u8) -> u16 {
    let overrides: &[u8] = match sex {
        Sex::Man => &MAN_FACE_PRESETS,
        Sex::Woman => &WOMAN_FACE_PRESETS,
    };
    9020 + u16::from(preset_value(overrides, preset))
}

/// The hair item preset `preset` of `sex` names (`ov_009::02188b14` type 3): the resolved
/// table value plus 9000.
pub fn hair_item(sex: Sex, preset: u8) -> u16 {
    let overrides: &[u8] = match sex {
        Sex::Man => &[],
        Sex::Woman => &WOMAN_HAIR_PRESETS,
    };
    9000 + u16::from(preset_value(overrides, preset))
}

/// The appearance pages' choices for one sex, as overlay 9 keeps them: one column per sex
/// (`+0xda3` selects it), face and hair preset indices, hair colour, skin tone and eye colour.
/// [`HeroLook::for_sex`] is the default of the two columns.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CreationAppearance {
    /// Face preset index 0..=`FACE_OPTIONS - 1` (page 5, `+0xda6`).
    pub face: u8,
    /// Hair preset index 0..=`HAIR_OPTIONS - 1` (page 3, `+0xdac`).
    pub hair: u8,
    /// Hair colour 0..=`HAIR_COLOUR_OPTIONS - 1` (page 4, `+0xdae`).
    pub hair_color: u8,
    /// Skin tone 0..=`SKIN_TONE_OPTIONS - 1` (page 6, `+0xdaa`).
    pub skin_tone: u8,
    /// Eye colour 0..=`EYE_COLOUR_OPTIONS - 1` (page 7, `+0xda8`).
    pub eye_color: u8,
}

impl CreationAppearance {
    /// The defaults `ov_009::02185634` seeds both columns with (before the `0xd95` mode-1
    /// overrides, which are not modelled).
    pub fn default_for(sex: Sex) -> Self {
        Self {
            face: DEFAULT_FACE,
            hair: DEFAULT_HAIR,
            hair_color: DEFAULT_HAIR_COLOUR[sex.index()],
            skin_tone: DEFAULT_SKIN_TONE,
            eye_color: DEFAULT_EYE_COLOUR[sex.index()],
        }
    }

    /// The value the page `part` shows.
    pub fn get(&self, part: Part) -> u8 {
        match part {
            Part::Hair => self.hair,
            Part::HairColour => self.hair_color,
            Part::Face => self.face,
            Part::SkinTone => self.skin_tone,
            Part::EyeColour => self.eye_color,
        }
    }

    /// Stores `value`, clamped to the page's option count (the list widget never leaves its
    /// range).
    pub fn set(&mut self, part: Part, value: u8) {
        let clamped = value.min(part.options().saturating_sub(1));
        match part {
            Part::Hair => self.hair = clamped,
            Part::HairColour => self.hair_color = clamped,
            Part::Face => self.face = clamped,
            Part::SkinTone => self.skin_tone = clamped,
            Part::EyeColour => self.eye_color = clamped,
        }
    }

    /// Moves the page's selection by `delta`, clamped to its first and last option.
    pub fn step(&mut self, part: Part, delta: i32) {
        let value = i32::from(self.get(part)) + delta;
        let last = i32::from(part.options().saturating_sub(1));
        self.set(part, value.clamp(0, last) as u8);
    }

    /// The look these choices give `sex`: the appearance fields over the sex's creation
    /// defaults (the opening outfit, body build and sex).
    pub fn to_look(&self, sex: Sex) -> HeroLook {
        HeroLook {
            face_item: face_item(sex, self.face),
            hair_item: hair_item(sex, self.hair),
            hair_color: self.hair_color,
            skin_tone: self.skin_tone,
            eye_color: self.eye_color,
            ..HeroLook::for_sex(sex)
        }
    }
}

/// Model numbers of faces and hairs: the 32-byte records of `itemdt_def.nat` (member of
/// `data/prm/itemdt_def.gp2`), a 32-byte header then one record per item, the item id at
/// `+4` of the record.
#[derive(Debug, Clone, Copy)]
pub struct ItemModels<'a>(&'a [u8]);

const RECORD: usize = 32;
const HEADER: usize = 0x20;

impl<'a> ItemModels<'a> {
    pub fn parse(data: &'a [u8]) -> Result<Self> {
        if data.len() < HEADER + RECORD {
            return Err(Error::Malformed("itemdt_def too short"));
        }
        Ok(Self(data))
    }

    /// `(letter, number)` of the model of item `id` for `sex`: the word 8 bytes before the
    /// id, bits 0–9 the man's number, 10–19 the woman's, 999 meaning the other sex's, bits
    /// 20–27 the letter (`func_020de234`). `None` for an unknown item or one without a model.
    pub fn model(&self, id: u16, sex: Sex) -> Option<(char, u16)> {
        let d = self.0;
        let mut at = HEADER;
        while at + 6 <= d.len() {
            if u16::from_le_bytes([d[at + 4], d[at + 5]]) == id {
                let word = u32::from_le_bytes(d[at - 4..at].try_into().ok()?);
                let (man, woman) = (word & 0x3ff, word >> 10 & 0x3ff);
                let n = match sex {
                    Sex::Man if man != 999 => man,
                    Sex::Man => woman,
                    Sex::Woman if woman != 999 => woman,
                    Sex::Woman => man,
                } as u16;
                let letter = char::from(u8::try_from(word >> 20 & 0xff).ok()?);
                return (n != 999 && letter.is_ascii_lowercase()).then_some((letter, n));
            }
            at += RECORD;
        }
        None
    }
}

/// Part model of a worn item by the wiki's naming rule: the thousands choose the letter
/// (12 `m` headgear, 13 `b` armour, 14 `a` arms, 15 `g` gloves, 16 `p` legwear, 17 `r`
/// footwear, 20 `w` weapon, 21 `s` shield), the rest is a three-digit number: `13007` is
/// `p_b007`.
pub fn item_part(id: u16) -> Option<String> {
    let letter = match id / 1000 {
        12 => 'm',
        13 => 'b',
        14 => 'a',
        15 => 'g',
        16 => 'p',
        17 => 'r',
        20 => 'w',
        21 => 's',
        _ => return None,
    };
    Some(format!("p_{letter}{:03}", id % 1000))
}

/// The hair's shape letter, from the headgear (`func_02072e94`): `a` with none, else the
/// headgear's model number ÷ 100 indexes `"bbdcc\0cea\0"`; `None` draws no hair (hundreds 5
/// and 9, and from ten up).
fn hair_shape(headgear_number: Option<u16>) -> Option<char> {
    let Some(n) = headgear_number else {
        return Some('a');
    };
    match n / 100 {
        0 | 1 => Some('b'),
        2 => Some('d'),
        3 | 4 | 6 => Some('c'),
        7 => Some('e'),
        8 => Some('a'),
        _ => None,
    }
}

/// The hair part and its colour texture.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hair {
    /// Model, `p_h060a` (`.nsbmd` member).
    pub model: String,
    /// Colour texture file, `p_h060a` (`.nsbtx` member; its texture is bound by name).
    pub texture: String,
}

/// Part names of one character, resolved against the parts that exist. Member names carry no
/// extension: `.nsbmd` for models, `.nsbtx` for texture files.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outfit {
    /// Body on the 14-bone rig (armour, or the underclothes `p_p090` without armour).
    pub body: String,
    /// Legs on the same rig; `None` when the body already is the underclothes.
    pub legs: Option<String>,
    /// Face, hung on the head bone.
    pub face: Option<String>,
    pub hair: Option<Hair>,
    /// Headgear, hung on the head bone.
    pub headgear: Option<String>,
    /// Arms texture file: the gloves, else the bare arms numbered as the armour.
    pub arms_texture: Option<String>,
    /// Footwear texture file.
    pub feet_texture: Option<String>,
}

/// Underclothes: a body, legs and feet made as a set for no item (wiki Character-Parts).
pub const UNDERCLOTHES: &str = "p_p090";

impl Outfit {
    /// Resolves `look`; `has(member)` tells whether a member (`p_b007.nsbmd`) is in
    /// `chara_pc.gp2`. A worn item without a part (the wiki lists such legwear ids) falls back
    /// to the underclothes or to nothing.
    pub fn resolve(look: &HeroLook, models: &ItemModels<'_>, has: impl Fn(&str) -> bool) -> Self {
        Self::resolve_with(look, models, None, has)
    }

    /// [`resolve`](Self::resolve) with the armour table (`itemdt_b`, parsed like `itemdt_def`):
    /// a hero without gloves draws its arms with `p_a<model number of the armour record>`
    /// (`func_02072ea4` with `param_3 == 5`: when the gloves word is 8010 or negative the
    /// number comes from `records[0]`, the armour's record, not from the arm item); the
    /// number follows the sex, so a woman in armour 13390 (model 390) takes `p_a390` while
    /// her arm item 14390 is model 391. Without the table the armour's item number stands in.
    pub fn resolve_with(
        look: &HeroLook,
        models: &ItemModels<'_>,
        armours: Option<&ItemModels<'_>>,
        has: impl Fn(&str) -> bool,
    ) -> Self {
        let model = |name: &str| has(&format!("{name}.nsbmd"));
        let texture = |name: &str| has(&format!("{name}.nsbtx"));
        let part = |id: Option<u16>| id.and_then(item_part).filter(|p| model(p));
        let number = |id: u16| id % 1000;
        let armour = part(look.armour);
        let (body, legs) = match armour {
            Some(body) => (
                body,
                Some(part(look.legwear).unwrap_or_else(|| UNDERCLOTHES.to_owned()))
                    .filter(|p| model(p)),
            ),
            None => (UNDERCLOTHES.to_owned(), None),
        };
        let headgear = part(look.headgear);
        let headgear_number = look.headgear.map(number);
        let hair = models
            .model(look.hair_item, look.sex)
            .filter(|&(letter, _)| letter == 'h')
            .and_then(|(_, n)| {
                let mut shape = hair_shape(headgear_number)?;
                if shape == 'c'
                    && look.hair_item == 9001
                    && headgear_number.map(|h| h / 100) == Some(3)
                {
                    shape = 'f';
                }
                let find = |shape: char| {
                    let name = format!("p_h{n:03}{shape}");
                    model(&name).then_some(name)
                };
                let model_name = find(shape).or_else(|| find('a'))?;
                // `p_h<ss><c>a.nsbtx`: style number ÷ 10, colour, `a`.
                let tex = |c: u8| format!("p_h{:02}{c}a", n / 10);
                let texture_name = [look.hair_color, 0]
                    .into_iter()
                    .map(tex)
                    .find(|t| texture(t))?;
                Some(Hair {
                    model: model_name,
                    texture: texture_name,
                })
            });
        let face = models
            .model(look.face_item, look.sex)
            .filter(|&(letter, _)| letter == 'f')
            .map(|(_, n)| format!("p_f{n:03}"))
            .filter(|p| model(p));
        let arms_texture = look
            .gloves
            .and_then(item_part)
            .filter(|p| texture(p))
            .or_else(|| {
                let armour = look.armour?;
                armours
                    .and_then(|table| table.model(armour, look.sex))
                    .map(|(_, n)| format!("p_a{n:03}"))
                    .filter(|p| texture(p))
            })
            .or_else(|| {
                look.armour
                    .map(|a| format!("p_a{:03}", number(a)))
                    .filter(|p| texture(p))
            });
        let feet_texture = look.footwear.and_then(item_part).filter(|p| texture(p));
        Self {
            body,
            legs,
            face,
            hair,
            headgear,
            arms_texture,
            feet_texture,
        }
    }
}

/// Default records `func_02072afc` substitutes for an empty slot (all in `itemdt_def`):
/// armour 1000 (slot 0), legwear 8001 (slot 1), footwear 994 (slot 6) and arms 8010 (slot 4
/// when neither gloves nor an arm item are set). Literals at `0x02072ca0`..`0x02072ca8`.
pub const DEFAULT_BODY_ITEM: u16 = 1000;
pub const DEFAULT_LEGS_ITEM: u16 = 8001;
pub const DEFAULT_FEET_ITEM: u16 = 994;
pub const DEFAULT_ARMS_ITEM: u16 = 8010;

/// The item whose record decides each recoloured part (`func_020730e0` looks the part's worn
/// item id up with `func_02083554` and reads its `kind` with `func_020de2a4`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PartItems {
    /// Part 0, the body model: the armour.
    pub body: u16,
    /// Part 1, the legs model: the legwear.
    pub legs: u16,
    /// Part 5, the arms texture: the gloves, else the arm item.
    pub arms: u16,
    /// Part 6, the footwear texture.
    pub feet: u16,
    /// Part 4, the hair colour texture: the hair item (part 3's, repeated).
    pub hair: u16,
    /// Part 7, the headgear model; `None` without one (no record, nothing written).
    pub head: Option<u16>,
}

impl HeroLook {
    /// The items `func_02072afc` puts in the recoloured parts' slots, with its defaults for
    /// an empty slot.
    pub fn part_items(&self) -> PartItems {
        // The arm word is the gloves, else the halfword at equipment `+0x16` (save `+374`),
        // else 8010. A hero made by the creation flow keeps no `+374` (its save writer does not
        // write it), but the DS holds 14007 there for the starting costume 13007 (hero object
        // of `pro1.ml1`): that one value is restored; any other armour without a saved arm
        // item falls to 8010 as the code does.
        let costume_arms = (self.armour == Some(13007)).then_some(14007);
        PartItems {
            body: self.armour.unwrap_or(DEFAULT_BODY_ITEM),
            legs: self.legwear.unwrap_or(DEFAULT_LEGS_ITEM),
            arms: self
                .gloves
                .or(self.arms_item)
                .or(costume_arms)
                .unwrap_or(DEFAULT_ARMS_ITEM),
            feet: self.footwear.unwrap_or(DEFAULT_FEET_ITEM),
            hair: self.hair_item,
            head: self.headgear,
        }
    }
}

/// The colour `kind` of every equipment-table item: word 0 of the item's stats entry
/// (`docs/re/characters.md` § "Skin, eyes and brows"). `func_020de2a4(record, 1, sex)` reads
/// it: a man bits 15–18 (`(w & 0x7ffff) >> 15`), a woman bits 23–26 (`(w << 5) >> 28`);
/// 1, 2 and 4 pick the two-, four- and eight-shade ramp, anything else writes nothing.
/// Members are `itemdt_<category>_<language>.nat` of `def`, `b`, `u`, `l`, `a` and `h`
/// (the stats table is the same in every language).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ItemColours {
    /// Item id → (category nibble of the record's `+0x08`, stats word 0).
    entries: BTreeMap<u16, (u8, u32)>,
}

impl ItemColours {
    /// Merges one category member. A member without a stats table (head flag bit 15 clear,
    /// the tools) adds nothing.
    ///
    /// # Errors
    /// [`nds_rom::Error`] when the member is shorter than its records and stats table, a
    /// record's id is not positive or its stats index is past the table.
    pub fn add_member(&mut self, data: &[u8]) -> Result<()> {
        let word = |at: usize| -> Result<u32> {
            data.get(at..at + 4)
                .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
                .ok_or(Error::Malformed("item table shorter than its records"))
        };
        let head = word(0)?;
        let count = (head & 0xffff) as usize;
        if head >> 31 == 0 {
            return Ok(());
        }
        let records_end = 12 + count * RECORD;
        if records_end + count * RECORD > data.len() {
            return Err(Error::Malformed("item table has no complete stats table"));
        }
        for index in 0..count {
            let at = 12 + index * RECORD;
            let id = i16::from_le_bytes([data[at + 0x18], data[at + 0x19]]);
            if id <= 0 {
                return Err(Error::Malformed("item table id not positive"));
            }
            let stats_index = word(at)? as usize;
            if stats_index >= count {
                return Err(Error::Malformed("item stats index past the table"));
            }
            let category = (word(at + 8)? & 0xf) as u8;
            let stats = word(records_end + stats_index * RECORD)?;
            self.entries.entry(id as u16).or_insert((category, stats));
        }
        Ok(())
    }

    /// The raw `kind` nibble `func_020de2a4(record, 1, sex)` returns for item `id`; `None`
    /// when the item has no record (`func_02083554` finds nothing and the part is left
    /// alone). A category above 7 other than `0xb` returns 0.
    pub fn kind(&self, id: u16, sex: Sex) -> Option<u8> {
        let &(category, word) = self.entries.get(&id)?;
        if category > 7 && category != 0xb {
            return Some(0);
        }
        Some(match sex {
            Sex::Man => ((word & 0x7_ffff) >> 15) as u8,
            Sex::Woman => ((word << 5) >> 28) as u8,
        })
    }

    /// [`kind`](Self::kind) as the ramp it selects.
    pub fn skin(&self, id: u16, sex: Sex) -> Option<Skin> {
        self.kind(id, sex).and_then(Skin::from_kind)
    }

    /// Number of items with a stats entry.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// The colour rows of `data/chara/palette.bin`: the tagged table `func_02099cb8` loads once
/// at startup (wiki Character-Colours; EU addresses, the file is byte-identical on both
/// releases). Its six handlers each read their record's values and store them as halfwords,
/// row after row, into a table of their own (`0x02109928`..`0x02109a54`). Rows are BGR555
/// colours, one ramp per skin tone (pale to dark), one pair per hair or eye colour.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CharacterColours {
    /// Tag `0x64` (`func_02099ac4`): the brow colour pair of each hair colour, 10 rows.
    pub brows: Vec<[u16; 2]>,
    /// Tag `0x65` (`func_02099b20`): the two-shade skin ramp of each tone, 8 rows.
    pub skin_two: Vec<[u16; 2]>,
    /// Tag `0x66` (`func_02099b7c`): the four-shade ramp of each tone, 8 rows.
    pub skin_four: Vec<[u16; 4]>,
    /// Tag `0x67` (`func_02099bd8`): the eight-shade ramp of each tone, 8 rows. The face
    /// takes this one, the body parts one of the three by its record's `kind`.
    pub skin_eight: Vec<[u16; 8]>,
    /// Tag `0x68` (`func_02099c34`): the eye colour pair of each eye colour, 8 rows.
    pub eyes: Vec<[u16; 2]>,
    /// Tag `0x69` (`func_02099c90`): one value; what reads it is **[unknown]**.
    pub single: u16,
}

/// Rows per table (`func_02099cb8` clears `0x12c` bytes, which the six tables fill exactly).
const BROWS: usize = 10;
const TONES: usize = 8;
const EYES: usize = 8;

/// Tag of each record and the table its handler fills.
const TAG_BROWS: u16 = 0x64;
const TAG_SKIN_TWO: u16 = 0x65;
const TAG_SKIN_FOUR: u16 = 0x66;
const TAG_SKIN_EIGHT: u16 = 0x67;
const TAG_EYES: u16 = 0x68;
const TAG_SINGLE: u16 = 0x69;

/// The shade count a body part's record selects (`func_020de2a4` returns 1, 2 or 4; 0 is
/// "no ramp"), which picks [`CharacterColours`]' two-, four- or eight-shade ramp.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Skin {
    Two,
    Four,
    Eight,
}

/// The rule `func_020730e0` applies to a part index (`CharaParts_GetPartNumbers`, USA
/// `func_02072afc`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColourRule {
    /// Part 2: `func_02099e18` writes the brow pair at slots 2–3, the eye pair at 4–5 and the
    /// tone's eight shades at 8–15 of the face palette.
    Face,
    /// Parts 0, 1, 5, 6 and 7 (body, legs, arms, footwear, headgear): `func_02099d34` writes the ramp of
    /// the part's item `kind` ([`ItemColours`]) at slot 2 of the **first** palette of the
    /// part's TEX0 (the copy loop never advances its destination).
    Skin(Skin),
    /// Part 4 (the hair colour texture): the same write at byte offset `0x10`, slot 8.
    HairSkin(Skin),
}

impl Skin {
    /// The ramp `func_02099d34`'s `param_2` selects: 1 two shades, 2 four, 4 eight; any other
    /// value copies nothing.
    pub fn from_kind(kind: u8) -> Option<Self> {
        match kind {
            1 => Some(Self::Two),
            2 => Some(Self::Four),
            4 => Some(Self::Eight),
            _ => None,
        }
    }

    /// The number of halfwords the ramp writes.
    pub fn shades(self) -> usize {
        match self {
            Self::Two => 2,
            Self::Four => 4,
            Self::Eight => 8,
        }
    }

    fn row(self, colours: &CharacterColours, tone: u8) -> Option<&[u16]> {
        let i = usize::from(tone);
        match self {
            Self::Two => colours.skin_two.get(i).map(|r| &r[..]),
            Self::Four => colours.skin_four.get(i).map(|r| &r[..]),
            Self::Eight => colours.skin_eight.get(i).map(|r| &r[..]),
        }
    }
}

/// `values` as `count` rows of `N` halfwords (`Script::Parameter::ToInt` stored as a
/// halfword per value).
fn rows<const N: usize>(values: &[u16], count: usize) -> Result<Vec<[u16; N]>> {
    if values.len() != count * N {
        return Err(Error::Malformed("palette.bin row count"));
    }
    Ok(values
        .as_chunks::<N>()
        .0
        .iter()
        .map(|row| core::array::from_fn(|i| row[i]))
        .collect())
}

/// Writes `row`'s colours at `slot` of `entries`; `false` when it does not fit.
fn write_entries(entries: &mut [u16], slot: usize, row: &[u16]) -> bool {
    let Some(target) = entries.get_mut(slot..slot + row.len()) else {
        return false;
    };
    target.copy_from_slice(row);
    true
}

/// [`write_entries`] on the RGBA entries the pipeline's textures are decoded from.
fn write_rgba(entries: &mut [[u8; 4]], slot: usize, row: &[u16]) -> bool {
    let Some(target) = entries.get_mut(slot..slot + row.len()) else {
        return false;
    };
    for (entry, &c) in target.iter_mut().zip(row) {
        *entry = colour_rgba(c);
    }
    true
}

/// [`write_entries`] on the cartridge's palette bytes, starting at a palette's first entry.
fn write_bytes(data: &mut [u8], slot: usize, row: &[u16]) -> bool {
    let Some(target) = data.get_mut(slot * 2..(slot + row.len()) * 2) else {
        return false;
    };
    for (out, &c) in target.as_chunks_mut::<2>().0.iter_mut().zip(row) {
        out.copy_from_slice(&c.to_le_bytes());
    }
    true
}

/// A recolour row over RGBA palette entries: the pure write of `func_020730e0`/`func_02099e18`
/// — the texels stay, the palette entries at `slot` change. Returns whether the row fit.
pub fn recolour_rgba(entries: &mut [[u8; 4]], slot: usize, row: &[u16]) -> bool {
    write_rgba(entries, slot, row)
}

/// [`recolour_rgba`] on BGR555 palette entries (the form the game's handlers write).
pub fn recolour_entries(entries: &mut [u16], slot: usize, row: &[u16]) -> bool {
    write_entries(entries, slot, row)
}

impl CharacterColours {
    /// Parses `data/chara/palette.bin` (`Table`: a count, a string pool at the end, one
    /// record per tag). Every table must be present with its exact row count; a malformed row
    /// is an error, never a panic.
    pub fn parse(data: &[u8]) -> Result<Self> {
        let table = Table::parse(data)?;
        let mut colours = Self {
            brows: Vec::new(),
            skin_two: Vec::new(),
            skin_four: Vec::new(),
            skin_eight: Vec::new(),
            eyes: Vec::new(),
            single: 0,
        };
        let mut seen = [false; 6];
        for record in &table.records {
            let values: Vec<u16> = record.values.iter().map(|v| v.int() as u16).collect();
            let slot = match record.kind {
                TAG_BROWS => {
                    colours.brows = rows(&values, BROWS)?;
                    0
                }
                TAG_SKIN_TWO => {
                    colours.skin_two = rows(&values, TONES)?;
                    1
                }
                TAG_SKIN_FOUR => {
                    colours.skin_four = rows(&values, TONES)?;
                    2
                }
                TAG_SKIN_EIGHT => {
                    colours.skin_eight = rows(&values, TONES)?;
                    3
                }
                TAG_EYES => {
                    colours.eyes = rows(&values, EYES)?;
                    4
                }
                TAG_SINGLE if values.len() == 1 => {
                    colours.single = values[0];
                    5
                }
                _ => return Err(Error::Malformed("palette.bin record")),
            };
            if core::mem::replace(&mut seen[slot], true) {
                return Err(Error::Malformed("palette.bin table twice"));
            }
        }
        if seen.iter().any(|seen| !seen) {
            return Err(Error::Malformed("palette.bin table missing"));
        }
        Ok(colours)
    }

    /// The face's three writes as `(slot, row)`: brow pair (hair colour), eye pair (eye
    /// colour) and the tone's eight shades. A colour past its table is left out (the game
    /// would read the next table or stale memory; presets stay in range).
    fn face_rows(&self, look: &HeroLook) -> [Option<(usize, &[u16])>; 3] {
        [
            self.brows
                .get(usize::from(look.hair_color))
                .map(|row| (2, &row[..])),
            self.eyes
                .get(usize::from(look.eye_color))
                .map(|row| (4, &row[..])),
            self.skin_eight
                .get(usize::from(look.skin_tone))
                .map(|row| (8, &row[..])),
        ]
    }

    /// Applies `rule` to one 16-colour palette of RGBA entries, as `func_020730e0` does to a
    /// part. Returns whether any row was written.
    pub fn recolour(&self, rule: ColourRule, look: &HeroLook, entries: &mut [[u8; 4]]) -> bool {
        match rule {
            ColourRule::Face => {
                let mut written = false;
                for (slot, row) in self.face_rows(look).into_iter().flatten() {
                    written |= write_rgba(entries, slot, row);
                }
                written
            }
            ColourRule::Skin(skin) => skin
                .row(self, look.skin_tone)
                .is_some_and(|row| write_rgba(entries, 2, row)),
            ColourRule::HairSkin(skin) => skin
                .row(self, look.skin_tone)
                .is_some_and(|row| write_rgba(entries, 8, row)),
        }
    }

    /// [`recolour`](Self::recolour) on the cartridge's palette bytes, starting at the TEX0's
    /// palette block. The face palette alone is written for a face; a body part's ramp goes
    /// to the **first** palette of the block only: `func_02099d34`'s copy loop
    /// (`0x02099de4`..`0x02099dfc`) counts the block in 32-byte steps but never advances its
    /// destination, and starts `size & 0x1f` bytes in when the block is longer than 32.
    /// Returns whether any row was written.
    pub fn recolour_block(&self, rule: ColourRule, look: &HeroLook, data: &mut [u8]) -> bool {
        match rule {
            ColourRule::Face => {
                let Some(face) = data.get_mut(..32) else {
                    return false;
                };
                let mut written = false;
                for (slot, row) in self.face_rows(look).into_iter().flatten() {
                    written |= write_bytes(face, slot, row);
                }
                written
            }
            ColourRule::Skin(skin) | ColourRule::HairSkin(skin) => {
                let slot = if matches!(rule, ColourRule::HairSkin(_)) {
                    8
                } else {
                    2
                };
                let Some(row) = skin.row(self, look.skin_tone) else {
                    return false;
                };
                let start = if data.len() > 0x20 {
                    data.len() & 0x1f
                } else {
                    0
                };
                data.get_mut(start..)
                    .is_some_and(|block| write_bytes(block, slot, row))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `itemdt_def` layout: the model word sits 8 bytes before the id, i.e. in the previous
    /// 32-byte slot's last four bytes.
    fn table(entries: &[(u16, u32)]) -> Vec<u8> {
        let mut d = vec![0u8; HEADER];
        for &(id, word) in entries {
            let at = d.len();
            d.extend([0u8; RECORD]);
            d[at + 4..at + 6].copy_from_slice(&id.to_le_bytes());
            d[at - 4..at].copy_from_slice(&word.to_le_bytes());
        }
        d
    }

    fn letter(c: char, man: u32, woman: u32) -> u32 {
        (u32::from(c as u8) << 20) | (woman << 10) | man
    }

    #[test]
    fn model_numbers_follow_sex_and_the_999_marker() {
        let d = table(&[
            (9006, letter('h', 60, 180)),
            (9010, letter('h', 200, 999)),
            (9011, letter('h', 999, 210)),
            (9024, letter('f', 4, 14)),
        ]);
        let m = ItemModels::parse(&d).unwrap();
        assert_eq!(m.model(9006, Sex::Man), Some(('h', 60)));
        assert_eq!(m.model(9006, Sex::Woman), Some(('h', 180)));
        assert_eq!(m.model(9010, Sex::Woman), Some(('h', 200)));
        assert_eq!(m.model(9011, Sex::Man), Some(('h', 210)));
        assert_eq!(m.model(9024, Sex::Woman), Some(('f', 14)));
        assert_eq!(m.model(1, Sex::Man), None);
    }

    #[test]
    fn items_name_parts_by_the_thousands() {
        assert_eq!(item_part(13007).as_deref(), Some("p_b007"));
        assert_eq!(item_part(12805).as_deref(), Some("p_m805"));
        assert_eq!(item_part(17120).as_deref(), Some("p_r120"));
        assert_eq!(item_part(9000), None);
    }

    #[test]
    fn hair_shape_follows_the_headgear() {
        assert_eq!(hair_shape(None), Some('a'));
        assert_eq!(hair_shape(Some(30)), Some('b'));
        assert_eq!(hair_shape(Some(250)), Some('d'));
        assert_eq!(hair_shape(Some(340)), Some('c'));
        assert_eq!(hair_shape(Some(805)), Some('a'));
        assert_eq!(hair_shape(Some(500)), None);
        assert_eq!(hair_shape(Some(900)), None);
        assert_eq!(hair_shape(Some(1200)), None);
    }

    #[test]
    fn missing_parts_fall_back() {
        let d = table(&[(9006, letter('h', 60, 180)), (9024, letter('f', 4, 14))]);
        let models = ItemModels::parse(&d).unwrap();
        let have = [
            "p_b007.nsbmd",
            "p_p090.nsbmd",
            "p_f004.nsbmd",
            "p_h060a.nsbmd",
            "p_h060a.nsbtx",
        ];
        let has = |n: &str| have.contains(&n);
        let mut look = HeroLook::new_game();
        let o = Outfit::resolve(&look, &models, has);
        assert_eq!(o.body, "p_b007");
        // p_p215 does not exist: underclothes legs.
        assert_eq!(o.legs.as_deref(), Some("p_p090"));
        assert_eq!(o.face.as_deref(), Some("p_f004"));
        assert_eq!(o.headgear, None);
        // Hair 060 with the halo (805 → `a`).
        assert_eq!(o.hair.as_ref().map(|h| h.model.as_str()), Some("p_h060a"));
        // Hair colour 5 has no file: colour 0.
        look.hair_color = 5;
        assert_eq!(
            Outfit::resolve(&look, &models, has).hair.map(|h| h.texture),
            Some("p_h060a".to_owned())
        );
        // No armour: the underclothes alone.
        look.armour = None;
        let o = Outfit::resolve(&look, &models, has);
        assert_eq!((o.body.as_str(), o.legs), ("p_p090", None));
    }

    /// The six tables with one distinguishable value each.
    fn colours() -> CharacterColours {
        CharacterColours {
            brows: (0..10).map(|i| [0x100 + i, 0x200 + i]).collect(),
            skin_two: (0..8).map(|i| [0x300 + i, 0x400 + i]).collect(),
            skin_four: (0..8)
                .map(|i| [0x500 + i, 0x600 + i, 0x700 + i, 0x800 + i])
                .collect(),
            skin_eight: (0..8)
                .map(|i| core::array::from_fn(|k| 0x900 + i as u16 * 8 + k as u16))
                .collect(),
            eyes: (0..8).map(|i| [0xa00 + i, 0xb00 + i]).collect(),
            single: 0x1234,
        }
    }

    fn look(hair_color: u8, eye_color: u8, skin_tone: u8) -> HeroLook {
        HeroLook {
            hair_color,
            eye_color,
            skin_tone,
            ..HeroLook::new_game()
        }
    }

    #[test]
    fn the_face_rule_writes_brows_eyes_and_eight_skin_shades() {
        let c = colours();
        let look = look(2, 3, 5);
        let mut entries = [[0u8; 4]; 16];
        assert!(c.recolour(ColourRule::Face, &look, &mut entries));
        // Brow pair at 2–3, eye pair at 4–5, the tone's eight shades at 8–15.
        assert_eq!(entries[0], [0; 4]);
        assert_eq!(entries[2], colour_rgba(0x102));
        assert_eq!(entries[3], colour_rgba(0x202));
        assert_eq!(entries[4], colour_rgba(0xa03));
        assert_eq!(entries[5], colour_rgba(0xb03));
        for (k, &word) in c.skin_eight[5].iter().enumerate() {
            assert_eq!(entries[8 + k], colour_rgba(word), "shade {k}");
        }
    }

    #[test]
    fn a_body_part_takes_the_tone_ramp_in_its_first_palette_only() {
        let c = colours();
        let look = look(0, 0, 2);
        let mut block = vec![0u8; 64];
        assert!(c.recolour_block(ColourRule::Skin(Skin::Four), &look, &mut block));
        for (k, &word) in c.skin_four[2].iter().enumerate() {
            let at = (2 + k) * 2;
            assert_eq!(u16::from_le_bytes([block[at], block[at + 1]]), word);
        }
        // Slots 0–1 and 6–15 of the first palette stay, and so does the whole second one.
        assert_eq!(&block[..4], &[0, 0, 0, 0]);
        assert_eq!(&block[12..], &[0; 52]);
    }

    #[test]
    fn a_block_longer_than_one_palette_starts_after_its_odd_bytes() {
        let c = colours();
        let look = look(0, 0, 0);
        // 0x28 bytes: `size & 0x1f` = 8 bytes skipped, as `func_02099d34` does.
        let mut block = vec![0u8; 0x28];
        assert!(c.recolour_block(ColourRule::Skin(Skin::Two), &look, &mut block));
        assert_eq!(&block[..8 + 4], &[0; 12]);
        assert_eq!(u16::from_le_bytes([block[12], block[13]]), c.skin_two[0][0]);
    }

    #[test]
    fn the_hair_texture_takes_the_ramp_at_slot_eight() {
        let c = colours();
        let look = look(0, 0, 1);
        let mut block = vec![0u8; 32];
        assert!(c.recolour_block(ColourRule::HairSkin(Skin::Eight), &look, &mut block));
        for (k, &word) in c.skin_eight[1].iter().enumerate() {
            let at = (8 + k) * 2;
            assert_eq!(u16::from_le_bytes([block[at], block[at + 1]]), word);
        }
        assert_eq!(&block[..16], &[0; 16]);
    }

    /// One equipment member: `count` records (id, category, stats index) then the stats
    /// table whose word 0 is given per index.
    fn equipment(records: &[(u16, u32, u32)], words: &[u32]) -> Vec<u8> {
        let count = records.len();
        let mut d = vec![0u8; 12 + count * 2 * RECORD];
        d[0..2].copy_from_slice(&(count as u16).to_le_bytes());
        d[2..4].copy_from_slice(&0x8000u16.to_le_bytes());
        for (i, &(id, category, index)) in records.iter().enumerate() {
            let at = 12 + i * RECORD;
            d[at..at + 4].copy_from_slice(&index.to_le_bytes());
            d[at + 8..at + 12].copy_from_slice(&category.to_le_bytes());
            d[at + 0x18..at + 0x1a].copy_from_slice(&id.to_le_bytes());
            let stats = 12 + count * RECORD + i * RECORD;
            d[stats..stats + 4].copy_from_slice(&words[i].to_le_bytes());
        }
        d
    }

    #[test]
    fn an_items_kind_is_a_nibble_of_its_stats_word_by_sex() {
        // Man bits 15–18 = 2, woman bits 23–26 = 4.
        let word = (2 << 15) | (4 << 23);
        let data = equipment(&[(13007, 2, 0), (22000, 8, 1)], &[word, word]);
        let mut kinds = ItemColours::default();
        kinds.add_member(&data).unwrap();
        assert_eq!(kinds.skin(13007, Sex::Man), Some(Skin::Four));
        assert_eq!(kinds.skin(13007, Sex::Woman), Some(Skin::Eight));
        assert_eq!(kinds.kind(22000, Sex::Man), Some(0), "category 8 returns 0");
        assert_eq!(kinds.kind(5, Sex::Man), None, "no record, no write");
        assert_eq!(Skin::from_kind(3), None);
        assert_eq!(Skin::from_kind(1), Some(Skin::Two));
    }

    #[test]
    fn empty_slots_take_the_default_records() {
        let mut look = HeroLook::new_game();
        look.armour = None;
        look.legwear = None;
        look.footwear = None;
        look.gloves = None;
        look.arms_item = None;
        let items = look.part_items();
        assert_eq!(
            (items.body, items.legs, items.arms, items.feet),
            (1000, 8001, 8010, 994)
        );
        look.gloves = Some(15024);
        look.arms_item = Some(14308);
        assert_eq!(
            look.part_items().arms,
            15024,
            "gloves win over the arm item"
        );
        look.gloves = None;
        assert_eq!(look.part_items().arms, 14308);
        look.arms_item = None;
        look.armour = Some(13007);
        assert_eq!(
            look.part_items().arms,
            14007,
            "the starting costume's arm record"
        );
        look.armour = Some(13309);
        assert_eq!(
            look.part_items().arms,
            8010,
            "no saved arm item: the default record"
        );
        assert_eq!(look.part_items().head, Some(12805));
        look.headgear = None;
        assert_eq!(look.part_items().head, None);
    }

    /// A bare-armed woman in armour 13390 draws `p_a390`, the armour record's model for her
    /// sex, not `p_a391`, the model of her arm item 14390.
    #[test]
    fn bare_arms_take_the_armour_records_model() {
        let armours = table(&[(13390, letter('b', 390, 390)), (13007, letter('b', 7, 8))]);
        let armours = ItemModels::parse(&armours).unwrap();
        let defs = table(&[(9006, letter('h', 60, 180)), (14390, letter('a', 390, 391))]);
        let models = ItemModels::parse(&defs).unwrap();
        let have = [
            "p_b390.nsbmd",
            "p_a390.nsbtx",
            "p_a391.nsbtx",
            "p_a007.nsbtx",
            "p_a008.nsbtx",
            "p_b007.nsbmd",
        ];
        let has = |n: &str| have.contains(&n);
        let mut look = HeroLook::for_sex(Sex::Woman);
        look.armour = Some(13390);
        look.arms_item = Some(14390);
        let o = Outfit::resolve_with(&look, &models, Some(&armours), has);
        assert_eq!(
            o.arms_texture.as_deref(),
            Some("p_a390"),
            "armour model, not 14390's 391"
        );
        look.armour = Some(13007);
        let o = Outfit::resolve_with(&look, &models, Some(&armours), has);
        assert_eq!(
            o.arms_texture.as_deref(),
            Some("p_a008"),
            "a woman's model of 13007"
        );
        look.sex = Sex::Man;
        let o = Outfit::resolve_with(&look, &models, Some(&armours), has);
        assert_eq!(o.arms_texture.as_deref(), Some("p_a007"));
        // Without the armour table the item number stands in.
        look.sex = Sex::Woman;
        let o = Outfit::resolve(&look, &models, has);
        assert_eq!(o.arms_texture.as_deref(), Some("p_a007"));
    }

    #[test]
    fn a_colour_past_its_table_leaves_the_palette_alone() {
        let c = colours();
        let mut entries = [[0u8; 4]; 16];
        // Eye colour 15 (the save keeps four bits) has no row: only the brow and tone are
        // written.
        assert!(c.recolour(ColourRule::Face, &look(0, 15, 0), &mut entries));
        assert_eq!(entries[4], [0; 4]);
        assert_eq!(entries[2], colour_rgba(0x100));
    }

    /// `data/chara/palette.bin` on the cartridge: the six tables, their row counts, and the
    /// values the wiki quotes (brows 0, eyes 0, tone 3's lightest shade, the single word).
    #[test]
    fn palette_bin_holds_the_six_colour_tables() {
        let Some(bytes) = testrom::load() else { return };
        let rom = nds_rom::Rom::parse(bytes).unwrap();
        let data = crate::map::rom_file(&rom, "data/chara/palette.bin").expect("palette.bin");
        let c = CharacterColours::parse(data).unwrap();
        assert_eq!(c.brows.len(), BROWS);
        assert_eq!(c.skin_two.len(), TONES);
        assert_eq!(c.skin_four.len(), TONES);
        assert_eq!(c.skin_eight.len(), TONES);
        assert_eq!(c.eyes.len(), EYES);
        assert_eq!(c.brows[0], [0x14e9, 0x359d]);
        assert_eq!(c.eyes[0], [0x2108, 0x1084]);
        assert_eq!(c.skin_eight[3][0], 0x46fe);
        assert_eq!(c.single, 0x1086);
    }

    /// The face palette of the new game's face (9024 is `p_f004`) is painted with brow pair
    /// 0, eye pair 0 and tone 3 — 7 of the 8 shades to the bit, the wiki's claim.
    #[test]
    fn the_cartridge_face_palette_matches_tone_three() {
        let Some(bytes) = testrom::load() else { return };
        let rom = nds_rom::Rom::parse(bytes).unwrap();
        let data = crate::map::rom_file(&rom, "data/chara/palette.bin").expect("palette.bin");
        let colours = CharacterColours::parse(data).unwrap();
        let pc = crate::map::rom_file(&rom, "data/pack_lv5/chara_pc.gp2").expect("chara_pc");
        let pc = crate::Gpc2::parse(pc).unwrap();
        let member = pc.find("p_f004.nsbmd").expect("p_f004");
        let part = pc.member(member).unwrap();
        let file = nds_rom::g3d::G3dFile::parse(&part).unwrap();
        let palette = &file.tex.as_ref().unwrap().palettes[0];
        assert_eq!(palette.color(2), colours.brows[0][0], "brow pair 0");
        assert_eq!(palette.color(4), colours.eyes[0][0], "eye pair 0");
        let same = (0..8)
            .filter(|&k| palette.color(8 + k) == colours.skin_eight[3][k])
            .count();
        assert_eq!(same, 7, "tone 3's eight shades on the cartridge");
    }

    /// The creation tables as overlay 9 applies them: the shared `00..09` with the per-sex
    /// prefixes of `ov_009::02188b14`, and the option counts `func_ov009_02188c2c` passes to
    /// each page's list.
    #[test]
    fn the_creation_presets_resolve_as_overlay_nine_does() {
        let faces = |sex: Sex| {
            (0..FACE_OPTIONS)
                .map(|p| face_item(sex, p))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            faces(Sex::Man),
            [9024, 9020, 9021, 9022, 9023, 9025, 9026, 9027, 9028, 9029],
            "the male face prefix [4, 0, 1, 2, 3] over the shared table"
        );
        assert_eq!(
            faces(Sex::Woman),
            [9021, 9020, 9022, 9023, 9024, 9025, 9026, 9027, 9028, 9029],
            "the female face prefix [1, 0]"
        );
        let hairs = |sex: Sex| {
            (0..HAIR_OPTIONS)
                .map(|p| hair_item(sex, p))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            hairs(Sex::Man),
            (9000..9010).collect::<Vec<_>>(),
            "the shared table for a man"
        );
        assert_eq!(
            hairs(Sex::Woman),
            [9006, 9000, 9001, 9002, 9003, 9004, 9005, 9007, 9008, 9009],
            "the female hair prefix [6, 0, 1, 2, 3, 4, 5], slots 7–9 shared"
        );
        assert_eq!(Part::ALL.len(), 5, "the five appearance pages");
        assert_eq!(
            Part::ALL,
            [
                Part::Hair,
                Part::HairColour,
                Part::Face,
                Part::SkinTone,
                Part::EyeColour
            ],
            "the original's page order"
        );
        assert_eq!(Part::Hair.options(), 10);
        assert_eq!(Part::HairColour.options(), 10);
        assert_eq!(Part::Face.options(), 10);
        assert_eq!(Part::SkinTone.options(), 8);
        assert_eq!(Part::EyeColour.options(), 8);
    }

    /// A page's selection stays inside its list: clamping at both ends, and `set` never stores
    /// an option the page does not have.
    #[test]
    fn the_options_clamp_to_their_page() {
        let mut appearance = CreationAppearance::default_for(Sex::Man);
        appearance.step(Part::Hair, -1);
        assert_eq!(appearance.hair, 0, "no option before the first");
        for _ in 0..HAIR_OPTIONS + 5 {
            appearance.step(Part::Hair, 1);
        }
        assert_eq!(appearance.hair, HAIR_OPTIONS - 1, "no option past the last");
        appearance.set(Part::EyeColour, 200);
        assert_eq!(appearance.eye_color, EYE_COLOUR_OPTIONS - 1);
        appearance.set(Part::SkinTone, 5);
        appearance.step(Part::SkinTone, -9);
        assert_eq!(appearance.skin_tone, 0);
        appearance.set(Part::HairColour, 7);
        assert_eq!(appearance.get(Part::HairColour), 7);
    }

    /// The columns' defaults are exactly the sex's creation look (`HeroLook::for_sex`): the two
    /// ways of naming them cannot drift.
    #[test]
    fn the_defaults_are_the_sexes_creation_look() {
        for sex in [Sex::Man, Sex::Woman] {
            assert_eq!(
                CreationAppearance::default_for(sex).to_look(sex),
                HeroLook::for_sex(sex)
            );
        }
        assert_eq!(HeroLook::for_sex(Sex::Man).face_item, 9024);
        assert_eq!(HeroLook::for_sex(Sex::Woman).hair_item, 9006);
        assert_eq!(HeroLook::for_sex(Sex::Woman).eye_color, 5);
        assert_eq!(HeroLook::for_sex(Sex::Woman).hair_color, 3);
    }

    /// Every option of every page exists on the cartridge: all ten face and ten hair presets
    /// of both sexes resolve to `chara_pc.gp2` parts, and `palette.bin` has one row per hair
    /// colour, skin tone and eye colour option.
    #[test]
    fn every_creation_option_resolves_on_the_cartridge() {
        let Some(bytes) = testrom::load() else { return };
        let rom = nds_rom::Rom::parse(bytes).unwrap();
        let defs = crate::map::rom_file(&rom, "data/prm/itemdt_def.gp2").expect("itemdt_def");
        let defs = crate::Gpc2::parse(defs).unwrap();
        let member = defs.find("itemdt_def.nat").expect("itemdt_def.nat");
        let member = defs.member(member).unwrap();
        let models = ItemModels::parse(&member).unwrap();
        let pc = crate::map::rom_file(&rom, "data/pack_lv5/chara_pc.gp2").expect("chara_pc");
        let pc = crate::Gpc2::parse(pc).unwrap();
        let has = |name: &str| pc.find(name).is_some();
        for sex in [Sex::Man, Sex::Woman] {
            for preset in 0..FACE_OPTIONS {
                let mut look = HeroLook::for_sex(sex);
                look.face_item = face_item(sex, preset);
                let expected = models
                    .model(look.face_item, sex)
                    .map(|(_, number)| format!("p_f{number:03}"));
                let outfit = Outfit::resolve(&look, &models, has);
                assert_eq!(
                    outfit.face, expected,
                    "{sex:?} face preset {preset} ({})",
                    look.face_item
                );
            }
            for preset in 0..HAIR_OPTIONS {
                let mut look = HeroLook::for_sex(sex);
                look.hair_item = hair_item(sex, preset);
                let outfit = Outfit::resolve(&look, &models, has);
                let hair = outfit.hair.unwrap_or_else(|| {
                    panic!("{sex:?} hair preset {preset} ({}) resolves", look.hair_item)
                });
                assert!(has(&format!("{}.nsbtx", hair.texture)), "{}", hair.texture);
            }
        }
        let colours = crate::map::rom_file(&rom, "data/chara/palette.bin").expect("palette.bin");
        let colours = CharacterColours::parse(colours).unwrap();
        assert_eq!(colours.brows.len(), usize::from(HAIR_COLOUR_OPTIONS));
        assert_eq!(colours.skin_eight.len(), usize::from(SKIN_TONE_OPTIONS));
        assert_eq!(colours.eyes.len(), usize::from(EYE_COLOUR_OPTIONS));
    }
}
