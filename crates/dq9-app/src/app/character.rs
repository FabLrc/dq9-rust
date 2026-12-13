//! The character-creation screen between the title's New Game row and the prologue: the
//! hero's name and sex, then the appearance pages the original's overlay 9 has (hair, hair
//! colour, face, skin tone, eye colour).
//!
//! The original's creation is overlay `ov_009` (`ov_009::021842a0` allocates it, the state
//! machine of `ov_009::02185634` builds the preview and the pages): a paginated editor whose
//! page table (`0x0218ab9c`, dispatched by `ov_009::02184a18`) is: 0 the loader, 1 the sex
//! (`021863d0`), 2 a size preset page (`021865dc`, `+0xda4`), 3 the hair style (`021868c4`),
//! 4 the hair colour (`021869d8`), 5 the face (`021866f0`), 6 the skin tone (`02186aec`),
//! 7 the eye colour (`02186c00`), 8 the name entry (`02186e00`), 9 `0218742c`, 10 the 3D
//! preview (`02187b34`) and 11 the end (`021883cc`). The editor starts at page 1 and the
//! appearance pages lead to the name, the name to 9, 9 to the preview, the preview to 11.
//! Each option page edits one per-sex byte `+0xda4`..`+0xdaf`; the option counts are the list
//! lengths `func_ov009_02188c2c` passes (5 for page 2, 10 hair, 10 hair colour, 10 face, 8
//! skin tone, 8 eye colour).
//!
//! Page 2 is not a face offset: `ov_009::02188bf8` reads a pair of FX12 factors per sex and
//! option (table `0x0218aa70`, five pairs each, default 2) and `ov_023::021e5e68` applies
//! them as the preview model's Object3D scale (x and z `width × height / 4096`, y `height`),
//! with the inverse on its attached sub-objects. Page 10 reuses the same pair to scale its
//! second object (`ov_009::02187b34` case 4). The value is never written to the save.
//!
//! The name-entry widget is `ov_003::0215f000` with the key handlers of `ov_003_0215ec90`;
//! the creation screen sizes it to **eight** glyphs (`*(widget + 0x14) = 8` in
//! `ov_009::02186e00`) and the save keeps one message-font glyph index per character
//! ([`dq9_formats::save::NAME_LEN`] bytes at `+0x140` / 320, zero-padded). An empty name does
//! not confirm: `ov_009::02189a4c` returns before setting the accepted flag when the buffer's
//! first byte is zero, so the screen stays.
//!
//! Facts and addresses: `docs/re/characters.md` § "Character creation"; the port's UX and
//! limits: `docs/app/character-creation.md`.

use super::App;
use super::status;
use dq9_formats::Font;
use dq9_formats::hero::{CreationAppearance, HeroLook, Part, Sex};
use dq9_formats::hero::{ItemModels, Outfit};
use dq9_formats::save::NAME_LEN;
use dq9_render::AnimatedScene;
use dq9_render::Renderer;
use dq9_render::ui::{Atlas, Quad, SCREEN};
use winit::keyboard::KeyCode;

/// The original's name limit, in glyphs (`*(entry + 0x14) = 8`, `ov_009::02186e00`); the save
/// field is wider ([`NAME_LEN`] bytes, zero-padded).
pub(super) const NAME_MAX: usize = 8;

/// The page the creation screen shows: the port's own screen for the name and the sex, the
/// original's size preset (page 2), then one page per appearance option (pages 3–7) and the
/// 3D preview (page 10).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Page {
    /// The name with its caret and the sex, enter confirms.
    Name,
    /// The original's page 2: five preview size presets per sex (`+0xda4`).
    Size,
    Appearance(Part),
    /// The original's page 10: the created hero drawn alone (`ov_009::02187b34`).
    Preview,
}

/// The five size presets of the original's page 2, per sex: width and height factors in FX12,
/// read by `ov_009::02188bf8` from `0x0218aa70` (five pairs per sex, `+0xda4` the index).
/// `ov_023::021e5e68` applies a pair as the preview model's scale: x and z
/// `width × height / 4096`, y `height`.
const SIZE_PRESETS: [[(u16, u16); 5]; 2] = [
    [
        (3768, 4255),
        (3637, 4136),
        (3850, 4014),
        (4132, 3891),
        (3870, 3764),
    ],
    [
        (3768, 4177),
        (3641, 4091),
        (3809, 3973),
        (4132, 3891),
        (3768, 3764),
    ],
];

/// The preset both sexes start on (`+0xda4` = 2, `ov_009::02185634`'s seed).
const SIZE_DEFAULT: u8 = 2;

/// The parts the current look resolves to, as the rig will assemble them: the preview line of
/// the appearance pages (`Outfit::resolve`, the same code the scene builds the hero with).
#[derive(Debug, Clone, PartialEq, Eq)]
struct Preview {
    face: Option<String>,
    hair: Option<String>,
    hair_texture: Option<String>,
}

/// The preview page's 3D frame: the hero's rig in a scene without a map
/// ([`AnimatedScene::bare`]), uploaded once when the page opens. The original's page 10 loads
/// the same models into an object of its own (`ov_009::02187b34` case 4).
pub(super) struct ModelPreview {
    pub(super) runtime: AnimatedScene,
    pub(super) renderer: Renderer,
}

impl std::fmt::Debug for ModelPreview {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ModelPreview")
    }
}

/// The creation screen's state: the typed name, the sex, the appearance columns and the page.
#[derive(Debug)]
pub(super) struct Creation {
    /// The name as message-font glyph indices (`Font::find` while typing).
    glyphs: Vec<u8>,
    sex: Sex,
    page: Page,
    /// One column per sex, as `ov_009` keeps them (`+0xda3` indexes `+0xda4`..`+0xdaf`).
    looks: [CreationAppearance; 2],
    /// Page 2's preset per sex (`+0xda4`), not saved: the original only scales its preview.
    sizes: [u8; 2],
    /// The look's resolved parts, refreshed when the choice changes; `None` until a ROM is
    /// available (the window's screen always has one).
    preview: Option<Preview>,
    /// The preview page's model, built when the page opens (window only: no GPU, no model).
    model: Option<ModelPreview>,
}

impl Creation {
    fn new() -> Self {
        Self {
            glyphs: Vec::new(),
            sex: Sex::Man,
            page: Page::Name,
            looks: [
                CreationAppearance::default_for(Sex::Man),
                CreationAppearance::default_for(Sex::Woman),
            ],
            sizes: [SIZE_DEFAULT; 2],
            preview: None,
            model: None,
        }
    }

    /// The typed glyphs, without the save's zero padding.
    pub(super) fn glyphs(&self) -> &[u8] {
        &self.glyphs
    }

    pub(super) fn sex(&self) -> Sex {
        self.sex
    }

    /// The choices of the selected sex (the arrows edit).
    fn appearance(&self) -> CreationAppearance {
        self.looks[self.sex.index()]
    }

    /// The page-2 preset of the selected sex.
    fn size(&self) -> u8 {
        self.sizes[self.sex.index()]
    }

    /// The width and height the selected preset gives the preview model in FX12: the table's
    /// pair, with x and z scaled by `height / 4096` (`ov_023::021e5e68`: `(w × h + 0x800) >> 12`
    /// on x and z, `h` on y).
    fn scale(&self) -> (u16, u16) {
        let (width, height) = SIZE_PRESETS[self.sex.index()][usize::from(self.size())];
        let scale = (i32::from(width) * i32::from(height) + 0x800) >> 12;
        (u16::try_from(scale).unwrap_or(u16::MAX), height)
    }

    /// The appearance the chosen options give the selected sex: the creation defaults of
    /// `ov_009::02185634` for everything the pages do not touch (outfit, body build).
    pub(super) fn look(&self) -> HeroLook {
        self.appearance().to_look(self.sex)
    }

    /// The preview page's model, when the page is up and the window built it (`app/draw.rs`
    /// presents it; a headless construction has none).
    pub(super) fn preview_model(&self) -> Option<&ModelPreview> {
        self.model.as_ref()
    }

    /// [`Creation::preview_model`] mutably: the renderer uploads its scene once, so the frame
    /// that draws it borrows it mutably.
    pub(super) fn preview_model_mut(&mut self) -> Option<&mut ModelPreview> {
        self.model.as_mut()
    }

    /// The look the preview page's model is built with: the confirmed look with page 2's
    /// preset as the body build, the field `HeroRig::build` turns into the Object3D scale
    /// (`+0x5c`, `0x10a × factor / 4096`). The preset is not part of the save, so the field
    /// the confirm starts keeps the default build.
    fn preview_look(&self) -> HeroLook {
        let (width, height) = self.scale();
        HeroLook {
            build: (width, height),
            ..self.look()
        }
    }

    /// The name as the save stores it: the glyphs, zero-padded to [`NAME_LEN`].
    pub(super) fn saved_name(&self) -> [u8; NAME_LEN] {
        let mut out = [0; NAME_LEN];
        let n = self.glyphs.len().min(NAME_LEN);
        out[..n].copy_from_slice(&self.glyphs[..n]);
        out
    }
}

/// Resolves `look`'s parts the way `HeroRig::build` does, without building the rig: the face
/// and hair the preview line names (`ItemModels` + `Outfit::resolve` over `chara_pc.gp2`).
fn preview_of(rom: &[u8], look: &HeroLook) -> Option<Preview> {
    let image = nds_rom::Rom::parse(rom).ok()?;
    let defs = dq9_formats::map::rom_file(&image, "data/prm/itemdt_def.gp2")?;
    let defs = dq9_formats::Gpc2::parse(defs).ok()?;
    let member = defs.find("itemdt_def.nat")?;
    let member = defs.member(member).ok()?;
    let models = ItemModels::parse(&member).ok()?;
    let pc = dq9_formats::map::rom_file(&image, "data/pack_lv5/chara_pc.gp2")?;
    let pc = dq9_formats::Gpc2::parse(pc).ok()?;
    let outfit = Outfit::resolve(look, &models, |name| pc.find(name).is_some());
    Some(Preview {
        face: outfit.face,
        hair: outfit.hair.as_ref().map(|hair| hair.model.clone()),
        hair_texture: outfit.hair.map(|hair| hair.texture),
    })
}

/// Builds the preview page's frame: the hero's rig in a scene without a map, uploaded to the
/// GPU once. `look.build` carries page 2's preset ([`Creation::preview_look`]), which the rig
/// turns into the model's Object3D scale exactly as `ov_023::021e5e68` does for the original.
fn model_preview(
    rom: &[u8],
    look: &HeroLook,
    gpu: &crate::gpu::Gpu,
) -> anyhow::Result<ModelPreview> {
    let image = nds_rom::Rom::parse(rom)?;
    let mut runtime = AnimatedScene::bare();
    runtime
        .add_hero(look, |path| dq9_formats::map::rom_file(&image, path))
        .map_err(|e| anyhow::anyhow!("the hero's rig: {e}"))?;
    let renderer = Renderer::new_with(
        &gpu.device,
        &gpu.queue,
        gpu.config.format,
        &runtime.scene,
        None,
    );
    Ok(ModelPreview { runtime, renderer })
}

/// The glyph index of a typed character in the message font. `None` when the font has no such
/// glyph, so a key the original's keyboard does not offer is not stored. A space is refused:
/// the message font's space is glyph 0 (`< >`), which is also the save field's zero
/// terminator, so a stored space would truncate the name (`docs/app/character-creation.md`).
fn glyph_for(font: &Font<'_>, byte: u8) -> Option<u8> {
    if !byte.is_ascii_graphic() {
        return None;
    }
    font.find(&[byte])
}

/// The character a key types (`None` for a key that is not a character): the DS keyboard's
/// letters (upper case with Shift), digits and the punctuation the port offers.
fn typed_char(code: KeyCode, shift: bool) -> Option<u8> {
    let letter = |upper: u8| if shift { upper } else { upper + b'a' - b'A' };
    Some(match code {
        KeyCode::KeyA => letter(b'A'),
        KeyCode::KeyB => letter(b'B'),
        KeyCode::KeyC => letter(b'C'),
        KeyCode::KeyD => letter(b'D'),
        KeyCode::KeyE => letter(b'E'),
        KeyCode::KeyF => letter(b'F'),
        KeyCode::KeyG => letter(b'G'),
        KeyCode::KeyH => letter(b'H'),
        KeyCode::KeyI => letter(b'I'),
        KeyCode::KeyJ => letter(b'J'),
        KeyCode::KeyK => letter(b'K'),
        KeyCode::KeyL => letter(b'L'),
        KeyCode::KeyM => letter(b'M'),
        KeyCode::KeyN => letter(b'N'),
        KeyCode::KeyO => letter(b'O'),
        KeyCode::KeyP => letter(b'P'),
        KeyCode::KeyQ => letter(b'Q'),
        KeyCode::KeyR => letter(b'R'),
        KeyCode::KeyS => letter(b'S'),
        KeyCode::KeyT => letter(b'T'),
        KeyCode::KeyU => letter(b'U'),
        KeyCode::KeyV => letter(b'V'),
        KeyCode::KeyW => letter(b'W'),
        KeyCode::KeyX => letter(b'X'),
        KeyCode::KeyY => letter(b'Y'),
        KeyCode::KeyZ => letter(b'Z'),
        KeyCode::Digit0 => b'0',
        KeyCode::Digit1 => b'1',
        KeyCode::Digit2 => b'2',
        KeyCode::Digit3 => b'3',
        KeyCode::Digit4 => b'4',
        KeyCode::Digit5 => b'5',
        KeyCode::Digit6 => b'6',
        KeyCode::Digit7 => b'7',
        KeyCode::Digit8 => b'8',
        KeyCode::Digit9 => b'9',
        KeyCode::Period => b'.',
        KeyCode::Comma => b',',
        KeyCode::Quote => b'\'',
        KeyCode::Minus => b'-',
        KeyCode::Slash => b'/',
        KeyCode::Semicolon => b';',
        _ => return None,
    })
}

/// The positions of a run of glyph indices: [`Font::layout`]'s advance and kerning, without a
/// text encoding step.
fn glyph_run(font: &Font<'_>, glyphs: &[u8]) -> (Vec<(u8, i32)>, i32) {
    let mut out = Vec::new();
    let (mut x, mut previous) = (0i32, 0xffu8);
    for &index in glyphs {
        let Some(glyph) = font.glyphs.get(usize::from(index)) else {
            continue;
        };
        x += i32::from(font.kerning(previous, index));
        out.push((index, x));
        x += i32::from(glyph.width) + 1;
        previous = index;
    }
    (out, x)
}

/// The creation screen's window on the 256×192 screen, as the title's (`docs/app/title.md`).
const WINDOW: [i32; 4] = [8, 8, 240, 176];
const MARGIN: i32 = 24;
const HEADING_TOP: i32 = 32;
const NAME_LABEL_TOP: i32 = 72;
const NAME_X: i32 = 88;
const SEX_LABEL_TOP: i32 = 104;
const SEX_X: i32 = 88;
const SEX_GAP: i32 = 64;
const APPEARANCE_LABEL_TOP: i32 = 64;
const OPTIONS_TOP: i32 = 88;
const OPTION_GAP: i32 = 18;
const PREVIEW_TOP: i32 = 112;
const TEXTURE_TOP: i32 = 128;
const FIRST_FOOTER_TOP: i32 = 136;
/// The preview page's text bands over the model: the title above, the preset and keys below.
const PREVIEW_BAND: i32 = 44;
const PREVIEW_HEADING_TOP: i32 = 8;
const PREVIEW_PARTS_TOP: i32 = 24;
const PREVIEW_FOOTER_BAND: i32 = 30;
const FOOTER_TOP: i32 = 152;
const BACKGROUND: [f32; 4] = [0.02, 0.03, 0.10, 1.0];
const WHITE: [f32; 4] = [1.0; 4];
const GREY: [f32; 4] = [0.55, 0.55, 0.6, 1.0];

impl App {
    /// Opens the creation screen from the title's New Game row. The field is not started
    /// yet: `options.new_game` only becomes true when the name is confirmed.
    pub(super) fn show_creation(&mut self) {
        self.session_over = false;
        self.title_pending = false;
        self.creation = Some(Creation::new());
        self.refresh_creation_preview();
        status(
            "character creation: type a name (8 glyphs at most), Left/Right: sex, Down: \
             appearance, Enter: confirm, Esc: back to the title",
        );
    }

    /// A key of the creation screen; `true` asks the window to close (never: Escape returns to
    /// the title, as the batch's flow asks).
    pub(super) fn creation_key(&mut self, code: KeyCode) -> bool {
        let shift = self.controls.held.contains(&KeyCode::ShiftLeft)
            || self.controls.held.contains(&KeyCode::ShiftRight);
        let page = self.creation.as_ref().map(|creation| creation.page);
        match code {
            KeyCode::Escape => match page {
                Some(Page::Name) | None => {
                    self.creation = None;
                    self.show_title();
                }
                _ => self.creation_page_prev(),
            },
            KeyCode::Enter => match page {
                Some(Page::Name) => self.creation_confirm(),
                Some(_) => self.creation_page_next(),
                None => self.creation_confirm(),
            },
            KeyCode::ArrowDown => self.creation_page_next(),
            KeyCode::ArrowUp => self.creation_page_prev(),
            KeyCode::Backspace => {
                if page == Some(Page::Name)
                    && let Some(creation) = &mut self.creation
                {
                    creation.glyphs.pop();
                }
            }
            KeyCode::ArrowLeft => self.creation_step(-1),
            KeyCode::ArrowRight => self.creation_step(1),
            _ => {
                if page == Some(Page::Name)
                    && let Some(byte) = typed_char(code, shift)
                {
                    self.creation_type(byte);
                }
            }
        }
        false
    }

    /// Left/Right: the sex on the name page (as the original's sex page), the preview size on
    /// the original's page 2, the option on an appearance page (all clamped to their list's
    /// ends, as the original's list widget never wraps).
    fn creation_step(&mut self, delta: i32) {
        let Some(page) = self.creation.as_ref().map(|creation| creation.page) else {
            return;
        };
        match page {
            Page::Name => {
                let sex = if delta < 0 { Sex::Man } else { Sex::Woman };
                if let Some(creation) = &mut self.creation {
                    creation.sex = sex;
                }
                self.refresh_creation_preview();
            }
            Page::Size => {
                if let Some(creation) = &mut self.creation {
                    let sex = creation.sex.index();
                    let value = i32::from(creation.sizes[sex]) + delta;
                    creation.sizes[sex] = value.clamp(0, 4) as u8;
                }
            }
            Page::Appearance(part) => {
                if let Some(creation) = &mut self.creation {
                    let sex = creation.sex;
                    creation.looks[sex.index()].step(part, delta);
                }
                self.refresh_creation_preview();
            }
            Page::Preview => {}
        }
    }

    /// The page after `page`: name → size → hair → hair colour → face → skin tone → eye
    /// colour → preview → name (the original's 1 → 2 → 3 … 7 → 8 → 9 → 10 chain; the port
    /// keeps the name and the sex on its first page and confirms there).
    fn next_page(page: Page) -> Page {
        match page {
            Page::Name => Page::Size,
            Page::Size => Page::Appearance(Part::Hair),
            Page::Appearance(part) => match Part::ALL.iter().position(|&p| p == part) {
                Some(index) if index + 1 < Part::ALL.len() => {
                    Page::Appearance(Part::ALL[index + 1])
                }
                _ => Page::Preview,
            },
            Page::Preview => Page::Name,
        }
    }

    /// The page before `page` (the name page stays, as the title is one Escape away).
    fn prev_page(page: Page) -> Page {
        match page {
            Page::Name => Page::Name,
            Page::Size => Page::Name,
            Page::Appearance(part) => match Part::ALL.iter().position(|&p| p == part) {
                Some(0) | None => Page::Size,
                Some(index) => Page::Appearance(Part::ALL[index - 1]),
            },
            Page::Preview => Page::Appearance(*Part::ALL.last().expect("appearance pages")),
        }
    }

    /// Down/Enter: the next page (name → size → hair → … → eyes → preview → name).
    fn creation_page_next(&mut self) {
        let Some(page) = self
            .creation
            .as_ref()
            .map(|creation| Self::next_page(creation.page))
        else {
            return;
        };
        self.set_creation_page(page);
    }

    /// Up/Escape: the previous page (preview → eyes → … → hair → size → name; the name page
    /// stays).
    fn creation_page_prev(&mut self) {
        let Some(page) = self
            .creation
            .as_ref()
            .map(|creation| Self::prev_page(creation.page))
        else {
            return;
        };
        self.set_creation_page(page);
    }

    /// Switches the page and keeps the preview page's model in step: built on the way in
    /// (once per entry), dropped on the way out.
    fn set_creation_page(&mut self, page: Page) {
        let Some(creation) = &mut self.creation else {
            return;
        };
        if creation.page == page {
            return;
        }
        creation.page = page;
        self.refresh_creation_model();
    }

    /// Builds the preview page's model when that page is up and drops it otherwise: a scene
    /// without a map ([`AnimatedScene::bare`]) and the hero's rig in it, uploaded once. The
    /// pose is the rig's stand frame (the page never steps a clock), so every visit draws the
    /// same picture. Without a window (the headless drivers) there is no GPU and no model.
    fn refresh_creation_model(&mut self) {
        let wanted = self
            .creation
            .as_ref()
            .is_some_and(|creation| creation.page == Page::Preview);
        if !wanted {
            if let Some(creation) = &mut self.creation {
                creation.model = None;
            }
            return;
        }
        let Some(creation) = &self.creation else {
            return;
        };
        let look = creation.preview_look();
        let (Some(rom), Some(gpu)) = (&self.rom, &self.gpu) else {
            status("character creation: the preview needs the window's renderer");
            return;
        };
        match model_preview(rom, &look, gpu) {
            Ok(model) => {
                if let Some(creation) = &mut self.creation {
                    creation.model = Some(model);
                }
            }
            Err(e) => status(&format!("character preview: {e:#}")),
        }
    }

    /// Re-resolves the look's parts for the preview line after a change (`Outfit::resolve`).
    fn refresh_creation_preview(&mut self) {
        let Some(look) = self.creation.as_ref().map(Creation::look) else {
            return;
        };
        let preview = self.rom.as_deref().and_then(|rom| preview_of(rom, &look));
        if let Some(creation) = &mut self.creation {
            creation.preview = preview;
        }
    }

    /// Appends one typed character as a message-font glyph index, up to [`NAME_MAX`]. A glyph
    /// the font does not have is dropped (the original's keyboard only offers glyphs it has).
    fn creation_type(&mut self, byte: u8) {
        let Some(creation) = &self.creation else {
            return;
        };
        if creation.glyphs().len() >= NAME_MAX {
            return;
        }
        let Some(glyph) = self.talk.with_ui(|_, font| glyph_for(font, byte)).flatten() else {
            return;
        };
        if let Some(creation) = &mut self.creation {
            creation.glyphs.push(glyph);
        }
    }

    /// Enter on the creation screen: the selected name, sex and appearance start the new game.
    /// An empty name is refused (`ov_009::02189a4c` never accepts one) and the screen stays;
    /// so is a name whose first glyph is 0, which the save would read back as an empty name.
    fn creation_confirm(&mut self) {
        let Some(creation) = &self.creation else {
            return;
        };
        if creation.glyphs().first().copied().unwrap_or(0) == 0 {
            status("character creation: the name cannot be empty");
            return;
        }
        let creation = self.creation.take().expect("checked above");
        self.options.new_game = true;
        self.options.save = None;
        self.options.map = None;
        self.options.event = None;
        self.options.battle = None;
        self.start_created_game(creation);
    }

    /// The quads of the creation screen: the port's own window, then the name/sex page or one
    /// appearance page, drawn with the game's font.
    pub(super) fn creation_quads(&self, atlas: &Atlas, font: &Font<'_>) -> Vec<Quad> {
        let mut out = Vec::new();
        let Some(creation) = &self.creation else {
            return out;
        };
        // The preview page draws the hero over the whole screen: it has no window frame, only
        // the heading and the hints over the model (`docs/app/character-creation.md`).
        if creation.page == Page::Preview {
            self.preview_page_quads(creation, atlas, font, &mut out);
            return out;
        }
        out.push(atlas.solid([0, 0, SCREEN.0 as i32, SCREEN.1 as i32], BACKGROUND));
        atlas.window(WINDOW, crate::talk::FILL, &mut out);
        let heading = b"Create your hero";
        let width = font.measure(heading);
        text(
            atlas,
            font,
            heading,
            WINDOW[0] + (WINDOW[2] - width) / 2,
            HEADING_TOP,
            WHITE,
            &mut out,
        );
        match creation.page {
            Page::Name => self.name_page_quads(creation, atlas, font, &mut out),
            Page::Size => Self::size_page_quads(creation, atlas, font, &mut out),
            Page::Appearance(part) => Self::appearance_quads(creation, part, atlas, font, &mut out),
            Page::Preview => {}
        }
        out
    }

    /// The name with its caret, the sex with Left/Right and the key hints.
    fn name_page_quads(
        &self,
        creation: &Creation,
        atlas: &Atlas,
        font: &Font<'_>,
        out: &mut Vec<Quad>,
    ) {
        text(
            atlas,
            font,
            b"Name:",
            WINDOW[0] + MARGIN,
            NAME_LABEL_TOP,
            WHITE,
            out,
        );
        let (run, advance) = glyph_run(font, creation.glyphs());
        atlas.text(&run, WINDOW[0] + NAME_X, NAME_LABEL_TOP, WHITE, out);
        if creation.glyphs().len() < NAME_MAX {
            let caret = WINDOW[0] + NAME_X + advance;
            out.push(atlas.solid(
                [caret, NAME_LABEL_TOP + 1, 2, i32::from(font.height) - 2],
                WHITE,
            ));
        }
        text(
            atlas,
            font,
            b"Sex:",
            WINDOW[0] + MARGIN,
            SEX_LABEL_TOP,
            WHITE,
            out,
        );
        for (index, label) in [b"Man".as_slice(), b"Woman".as_slice()]
            .into_iter()
            .enumerate()
        {
            let x = WINDOW[0] + SEX_X + index as i32 * SEX_GAP;
            let selected = (index == 0) == (creation.sex == Sex::Man);
            if selected {
                out.push(atlas.solid(
                    [
                        x - 4,
                        SEX_LABEL_TOP - 3,
                        font.measure(label) + 8,
                        i32::from(font.height) + 4,
                    ],
                    crate::talk::SELECTED,
                ));
            }
            text(atlas, font, label, x, SEX_LABEL_TOP, WHITE, out);
        }
        let pages = b"Down: size, looks and preview";
        let width = font.measure(pages);
        text(
            atlas,
            font,
            pages,
            WINDOW[0] + (WINDOW[2] - width) / 2,
            WINDOW[1] + FIRST_FOOTER_TOP,
            GREY,
            out,
        );
        let hint = b"Left/Right: sex   Enter: confirm   Esc: back";
        let width = font.measure(hint);
        text(
            atlas,
            font,
            hint,
            WINDOW[0] + (WINDOW[2] - width) / 2,
            WINDOW[1] + FOOTER_TOP,
            GREY,
            out,
        );
    }

    /// One appearance page: the option's number, the page's whole list with the selection
    /// highlighted, and the parts the look resolves to (the preview the rig builds).
    fn appearance_quads(
        creation: &Creation,
        part: Part,
        atlas: &Atlas,
        font: &Font<'_>,
        out: &mut Vec<Quad>,
    ) {
        let value = creation.appearance().get(part);
        let label = format!("{}: {} / {}", part.label(), value + 1, part.options());
        text(
            atlas,
            font,
            label.as_bytes(),
            WINDOW[0] + MARGIN,
            APPEARANCE_LABEL_TOP,
            WHITE,
            out,
        );
        for index in 0..part.options() {
            let x = WINDOW[0] + MARGIN + i32::from(index) * OPTION_GAP;
            let number = (index + 1).to_string();
            if index == value {
                out.push(atlas.solid(
                    [
                        x - 3,
                        OPTIONS_TOP - 3,
                        font.measure(number.as_bytes()) + 6,
                        i32::from(font.height) + 4,
                    ],
                    crate::talk::SELECTED,
                ));
            }
            text(atlas, font, number.as_bytes(), x, OPTIONS_TOP, WHITE, out);
        }
        Self::parts_line(creation, atlas, font, PREVIEW_TOP, out);
        if part == Part::HairColour
            && let Some(Some(texture)) = creation.preview.as_ref().map(|p| p.hair_texture.as_ref())
        {
            let texture = format!("{texture}.nsbtx");
            let width = font.measure(texture.as_bytes());
            text(
                atlas,
                font,
                texture.as_bytes(),
                WINDOW[0] + (WINDOW[2] - width) / 2,
                TEXTURE_TOP,
                GREY,
                out,
            );
        }
        Self::hint_line(
            atlas,
            font,
            b"Left/Right: change   Enter: next   Esc: back",
            out,
        );
    }

    /// The original's page 2 (`ov_009::021865dc`): the five preview size presets of the
    /// selected sex, the scale the pair gives the model, the resolved parts and the hints.
    /// The preset only sizes the preview: the confirmed look keeps the default build.
    fn size_page_quads(creation: &Creation, atlas: &Atlas, font: &Font<'_>, out: &mut Vec<Quad>) {
        let value = creation.size();
        let label = format!("Preview size: {} / 5", value + 1);
        text(
            atlas,
            font,
            label.as_bytes(),
            WINDOW[0] + MARGIN,
            APPEARANCE_LABEL_TOP,
            WHITE,
            out,
        );
        for index in 0..5u8 {
            let x = WINDOW[0] + MARGIN + i32::from(index) * OPTION_GAP;
            let number = (index + 1).to_string();
            if index == value {
                out.push(atlas.solid(
                    [
                        x - 3,
                        OPTIONS_TOP - 3,
                        font.measure(number.as_bytes()) + 6,
                        i32::from(font.height) + 4,
                    ],
                    crate::talk::SELECTED,
                ));
            }
            text(atlas, font, number.as_bytes(), x, OPTIONS_TOP, WHITE, out);
        }
        let (width, height) = creation.scale();
        let percent = |fx: u16| (i32::from(fx) * 100 + 2048) / 4096;
        let scale = format!("Width {} %   Height {} %", percent(width), percent(height));
        let width = font.measure(scale.as_bytes());
        text(
            atlas,
            font,
            scale.as_bytes(),
            WINDOW[0] + (WINDOW[2] - width) / 2,
            PREVIEW_TOP,
            WHITE,
            out,
        );
        Self::parts_line(creation, atlas, font, TEXTURE_TOP, out);
        Self::hint_line(
            atlas,
            font,
            b"Left/Right: change   Enter: next   Esc: back",
            out,
        );
    }

    /// The original's page 10 (`ov_009::02187b34`): the created hero drawn by the app's own
    /// renderer (`app/draw.rs`), so the text is two translucent bands over the model: the title
    /// and the look above, the preset and the keys below. Without a renderer (a headless
    /// construction) the screen is the placeholder panel and these bands.
    fn preview_page_quads(
        &self,
        creation: &Creation,
        atlas: &Atlas,
        font: &Font<'_>,
        out: &mut Vec<Quad>,
    ) {
        let (wide, tall) = (SCREEN.0 as i32, SCREEN.1 as i32);
        let band = [0.02, 0.03, 0.10, 0.72];
        out.push(atlas.solid([0, 0, wide, PREVIEW_BAND], band));
        let heading = b"Your hero";
        let width = font.measure(heading);
        text(
            atlas,
            font,
            heading,
            (wide - width) / 2,
            PREVIEW_HEADING_TOP,
            WHITE,
            out,
        );
        Self::parts_line_at(creation, atlas, font, 0, wide, PREVIEW_PARTS_TOP, out);
        out.push(atlas.solid(
            [0, tall - PREVIEW_FOOTER_BAND, wide, PREVIEW_FOOTER_BAND],
            band,
        ));
        let (size, height) = creation.scale();
        let percent = |fx: u16| (i32::from(fx) * 100 + 2048) / 4096;
        let line = format!(
            "Preview size {} / 5   {} % × {} %",
            creation.size() + 1,
            percent(size),
            percent(height)
        );
        let width = font.measure(line.as_bytes());
        text(
            atlas,
            font,
            line.as_bytes(),
            (wide - width) / 2,
            tall - PREVIEW_FOOTER_BAND + 4,
            WHITE,
            out,
        );
        let hint = b"Enter: back to the name   Esc: back";
        let width = font.measure(hint);
        text(
            atlas,
            font,
            hint,
            (wide - width) / 2,
            tall - i32::from(font.height) - 4,
            GREY,
            out,
        );
    }

    /// The parts the look resolves to (the face and hair models the rig assembles), centred in
    /// the screen's window at `top`.
    fn parts_line(
        creation: &Creation,
        atlas: &Atlas,
        font: &Font<'_>,
        top: i32,
        out: &mut Vec<Quad>,
    ) {
        Self::parts_line_at(
            creation,
            atlas,
            font,
            WINDOW[0],
            WINDOW[0] + WINDOW[2],
            top,
            out,
        );
    }

    /// [`Creation::parts_line`] between `left` and `right` (the preview page's whole screen).
    #[allow(clippy::too_many_arguments)]
    fn parts_line_at(
        creation: &Creation,
        atlas: &Atlas,
        font: &Font<'_>,
        left: i32,
        right: i32,
        top: i32,
        out: &mut Vec<Quad>,
    ) {
        let preview = match &creation.preview {
            Some(preview) => format!(
                "{}  {}",
                preview.face.as_deref().unwrap_or("-"),
                preview.hair.as_deref().unwrap_or("-")
            ),
            None => "no model preview (no ROM)".to_owned(),
        };
        let width = font.measure(preview.as_bytes());
        text(
            atlas,
            font,
            preview.as_bytes(),
            left + (right - left - width) / 2,
            top,
            WHITE,
            out,
        );
    }

    /// A grey hint centred in the window, above the screen's bottom edge.
    fn hint_line(atlas: &Atlas, font: &Font<'_>, hint: &[u8], out: &mut Vec<Quad>) {
        let width = font.measure(hint);
        text(
            atlas,
            font,
            hint,
            WINDOW[0] + (WINDOW[2] - width) / 2,
            WINDOW[1] + FOOTER_TOP,
            GREY,
            out,
        );
    }
}

fn text(
    atlas: &Atlas,
    font: &Font<'_>,
    text: &[u8],
    x: i32,
    y: i32,
    color: [f32; 4],
    out: &mut Vec<Quad>,
) {
    let (glyphs, _) = font.layout(text);
    atlas.text(&glyphs, x, y, color, out);
}

#[cfg(all(test, windows))]
mod tests;
