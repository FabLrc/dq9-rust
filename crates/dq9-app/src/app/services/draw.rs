//! Drawing of the facility screens: the rows, the notices and the priest's line as quads in the
//! message window's geometry. The Confession has the DS's own lower-screen layout: the field's
//! message window for the line, the service list, the status window, the purse and the 38×42
//! answer window beside the list (`docs/app/field-menu.md`, § "The Confession's screen").
use super::ConfessionStep;
use super::GREY;
use super::MARGIN;
use super::MENU;
use super::Notice;
use super::ROW;
use super::SLOTS;
use super::Screen;
use super::Services;
use super::ShopMode;
use super::Source;
use super::VISIBLE_ROWS;
use super::WHITE;
use super::WINDOW;
use super::replace_tag;
use super::service_name;
use super::substitute_values;
use dq9_core::facility::inn;
use dq9_core::party::HELD_ITEMS;
use dq9_core::party::Party;
use dq9_core::talk::Names;
use dq9_formats::Font;
use dq9_render::ui::Atlas;
use dq9_render::ui::Quad;
/// The Confession's windows on the 256×192 DS screen, measured from the capture's pixels
/// (`build/evidence/j5-confession-capture/geometry.txt`; `docs/app/field-menu.md`,
/// § "The Confession's screen"): the service list x 153–246, y 15–110, the status window
/// x 9–118, y 17–94, the purse x 162–246, y 1–14 and the answer window x 215–252, y 73–114.
/// The line is that screen's field message window (`crate::talk::WINDOW`, measured x 3–252,
/// y 117–188), not a new rectangle.
const CONFESSION_LIST: [i32; 4] = [153, 15, 94, 96];
const CONFESSION_STATUS: [i32; 4] = [9, 17, 110, 78];
const CONFESSION_PURSE: [i32; 4] = [162, 1, 85, 14];
const CONFESSION_ANSWER: [i32; 4] = [215, 73, 38, 42];
/// Rows of text a DS window holds (`win+0x9a4 = 3`, `0x0204501c`): the line's window shows its
/// page's last three rows, the way the DS leaves a page that outgrew the box after scrolling.
const CONFESSION_ROWS: usize = 3;
/// The orange the DS marks the service list's chosen row and the answer cursor with.
const ORANGE: [f32; 4] = [0.95, 0.55, 0.1, 0.95];
/// An HP bar of the status window, and MP one.
const HP_BAR: [f32; 4] = [0.25, 0.8, 0.3, 1.0];
const MP_BAR: [f32; 4] = [0.35, 0.55, 1.0, 1.0];
const BAR_TRACK: [f32; 4] = [0.08, 0.08, 0.12, 0.85];
/// The words of a `str_ch` line: the `*: ` style marker that opens the line and **every**
/// page is the message loop's leading byte, not text (`Msg_ConsumeLeadingTags`, `0x0206a3d0`;
/// **[hypothesis]** that `*:` is the marker's spelling in the file — the field's own window
/// does not draw it, and 1010's two pages each carry one).
pub(super) fn confession_words(text: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len());
    let mut at_page = true;
    let mut i = 0;
    while i < text.len() {
        let rest = &text[i..];
        if rest[0] == b'<' {
            let end = rest
                .iter()
                .position(|&byte| byte == b'>')
                .unwrap_or(rest.len() - 1);
            let tag = &rest[..=end];
            out.extend_from_slice(tag);
            if tag.len() >= 5 && tag[1..5].eq_ignore_ascii_case(b"PAGE") {
                at_page = true;
            }
            i += end + 1;
            continue;
        }
        if at_page && rest.starts_with(b"*: ") {
            i += 3;
            at_page = false;
            continue;
        }
        if at_page && !rest[0].is_ascii_whitespace() {
            at_page = false;
        }
        out.push(rest[0]);
        i += 1;
    }
    out
}

/// The lines of a message as glyphs, through the game's own layout (`talk::prepare`).
pub(super) fn glyph_lines(font: &Font<'_>, text: &[u8], width: i32) -> Vec<Vec<(u8, i32)>> {
    let script = dq9_core::talk::prepare(font, text, &Names::default(), width);
    let mut lines = vec![Vec::new()];
    for op in script.ops {
        match op {
            dq9_core::talk::Op::Glyph { glyph, x } => {
                lines.last_mut().unwrap().push((glyph, x));
            }
            dq9_core::talk::Op::Line | dq9_core::talk::Op::Page => lines.push(Vec::new()),
            dq9_core::talk::Op::Name(plate) => {
                lines.last_mut().unwrap().extend(plate.glyphs);
            }
            _ => {}
        }
    }
    lines.retain(|line| !line.is_empty());
    lines
}

/// A line's pages as the message window plays them: each `<PAGE>` starts one, each line break
/// or wrap a row (`dq9_core::talk::prepare`). Empty trailing pages and rows are dropped, so
/// 1011's trailing marker leaves the one page its words fill (and [`super::confession_pages`]
/// counts the same pages from the raw tags).
pub(super) fn glyph_pages(font: &Font<'_>, text: &[u8], width: i32) -> Vec<Vec<Vec<(u8, i32)>>> {
    let script = dq9_core::talk::prepare(font, text, &Names::default(), width);
    let mut pages = vec![vec![Vec::new()]];
    for op in script.ops {
        match op {
            dq9_core::talk::Op::Glyph { glyph, x } => {
                pages
                    .last_mut()
                    .unwrap()
                    .last_mut()
                    .unwrap()
                    .push((glyph, x));
            }
            dq9_core::talk::Op::Line => pages.last_mut().unwrap().push(Vec::new()),
            dq9_core::talk::Op::Page => pages.push(vec![Vec::new()]),
            dq9_core::talk::Op::Name(plate) => {
                pages
                    .last_mut()
                    .unwrap()
                    .last_mut()
                    .unwrap()
                    .extend(plate.glyphs);
            }
            _ => {}
        }
    }
    for page in &mut pages {
        page.retain(|line| !line.is_empty());
    }
    pages.retain(|page| !page.is_empty());
    if pages.is_empty() {
        pages.push(Vec::new());
    }
    pages
}

/// The party's status window: each member a row with the level and an HP and an MP bar, the
/// DS's 109×77 window (`CONFESSION_STATUS`).
fn confession_status_quads(atlas: &Atlas, font: &Font<'_>, party: &Party, out: &mut Vec<Quad>) {
    atlas.window(CONFESSION_STATUS, crate::talk::FILL, out);
    for (row, member) in party.members.iter().take(4).enumerate() {
        let y = CONFESSION_STATUS[1] + 3 + row as i32 * 18;
        let level = format!("Lv{}", member.level());
        atlas_text(
            atlas,
            font,
            level.as_bytes(),
            CONFESSION_STATUS[0] + 4,
            y,
            WHITE,
            out,
        );
        let bar = [CONFESSION_STATUS[0] + 30, y + 3, 74, 4];
        confession_bar(atlas, bar, member.hp, member.max_hp, HP_BAR, out);
        confession_bar(
            atlas,
            [bar[0], y + 10, bar[2], bar[3]],
            member.mp,
            member.max_mp,
            MP_BAR,
            out,
        );
    }
}

/// A bar of the status window: its dark track and the filled part, one pixel at least for a
/// non-zero value.
fn confession_bar(
    atlas: &Atlas,
    [x, y, width, height]: [i32; 4],
    value: u16,
    max: u16,
    color: [f32; 4],
    out: &mut Vec<Quad>,
) {
    out.push(atlas.solid([x, y, width, height], BAR_TRACK));
    if value > 0 && max > 0 {
        let filled = (width as f32 * f32::from(value) / f32::from(max)).round() as i32;
        out.push(atlas.solid([x, y, filled.clamp(1, width), height], color));
    }
}

/// The purse: the party's gold right-aligned in the DS's 85×14 window (`CONFESSION_PURSE`).
fn confession_purse_quads(atlas: &Atlas, font: &Font<'_>, party: &Party, out: &mut Vec<Quad>) {
    atlas.window(CONFESSION_PURSE, crate::talk::FILL, out);
    let gold = format!("{}G", party.gold);
    let x = CONFESSION_PURSE[0] + CONFESSION_PURSE[2] - 4 - font.measure(gold.as_bytes());
    atlas_text(
        atlas,
        font,
        gold.as_bytes(),
        x,
        CONFESSION_PURSE[1] + 1,
        WHITE,
        out,
    );
}

/// The answer window (38×42 at `CONFESSION_ANSWER`): "Yes" over "No", the chosen row marked
/// with the DS's orange arrow. The marker is a quad because the game font draws `>` blank
/// (`dq9re font --text ">Yes"` inks only "Yes"; `docs/app/field-menu.md`).
fn confession_answer_quads(atlas: &Atlas, font: &Font<'_>, choice: usize, out: &mut Vec<Quad>) {
    atlas.window(CONFESSION_ANSWER, crate::talk::FILL, out);
    for (row, label) in [b"Yes".as_slice(), b"No".as_slice()].iter().enumerate() {
        let y = CONFESSION_ANSWER[1] + 8 + row as i32 * 20;
        if row == choice {
            for (dy, width) in [(0, 2), (2, 4), (5, 6), (8, 4), (10, 2)] {
                out.push(atlas.solid([CONFESSION_ANSWER[0] + 4, y + dy, width, 2], ORANGE));
            }
        }
        atlas_text(atlas, font, label, CONFESSION_ANSWER[0] + 13, y, WHITE, out);
    }
}
/// Draws a titled window with its rows, the cursor's row highlighted, and a footer.
pub(super) fn draw_rows(
    atlas: &Atlas,
    font: &Font<'_>,
    title: &[u8],
    rows: &[(Vec<u8>, bool)],
    cursor: Option<usize>,
    footer: &[u8],
) -> Vec<Quad> {
    let mut out = Vec::new();
    atlas.window(WINDOW, crate::talk::FILL, &mut out);
    atlas_text(
        atlas,
        font,
        title,
        WINDOW[0] + MARGIN[0],
        WINDOW[1] + MARGIN[1],
        WHITE,
        &mut out,
    );
    let start = cursor.map_or(0, |cursor| cursor.saturating_sub(3));
    for (visible, (label, enabled)) in rows.iter().skip(start).take(VISIBLE_ROWS).enumerate() {
        let index = start + visible;
        let y = WINDOW[1] + MARGIN[1] + 20 + visible as i32 * ROW;
        if cursor == Some(index) {
            out.push(atlas.solid(
                [WINDOW[0] + 6, y - 2, WINDOW[2] - 12, ROW - 2],
                crate::talk::SELECTED,
            ));
        }
        let color = if *enabled { WHITE } else { GREY };
        let fitted = fit(font, label, WINDOW[2] - 2 * MARGIN[0]);
        atlas_text(
            atlas,
            font,
            &fitted,
            WINDOW[0] + MARGIN[0],
            y,
            color,
            &mut out,
        );
    }
    let fitted = fit(font, footer, WINDOW[2] - 2 * MARGIN[0]);
    atlas_text(
        atlas,
        font,
        &fitted,
        WINDOW[0] + MARGIN[0],
        WINDOW[1] + WINDOW[3] - MARGIN[1] - 8,
        GREY,
        &mut out,
    );
    out
}

pub(super) fn atlas_text(
    atlas: &Atlas,
    font: &Font<'_>,
    bytes: &[u8],
    x: i32,
    y: i32,
    color: [f32; 4],
    out: &mut Vec<Quad>,
) {
    let (glyphs, _) = font.layout(bytes);
    atlas.text(&glyphs, x, y, color, out);
}

/// Cuts `bytes` to what `width` pixels hold (a whole glyph at a time).
pub(super) fn fit(font: &Font<'_>, bytes: &[u8], width: i32) -> Vec<u8> {
    if font.measure(bytes) <= width {
        return bytes.to_vec();
    }
    let mut out = Vec::new();
    for &byte in bytes {
        out.push(byte);
        if font.measure(&out) > width {
            out.pop();
            break;
        }
    }
    out
}

impl Services {
    /// The quads of the menu on the 256×192 screen; `None` when nothing is open.
    pub fn quads(&self, atlas: &Atlas, font: &Font<'_>, party: &Party) -> Option<Vec<Quad>> {
        if !self.is_open() {
            return None;
        }
        if self.screen == Screen::Notice {
            return Some(self.notice_quads(atlas, font));
        }
        if self.screen == Screen::Priest {
            return Some(self.priest_quads(atlas, font));
        }
        let mut title = Vec::new();
        let mut rows: Vec<(Vec<u8>, bool)> = Vec::new();
        let mut footer = Vec::new();
        let mut cursor = None;
        match self.screen {
            Screen::Closed => return None,
            Screen::Menu => {
                title.extend_from_slice(b"Field");
                for (label, _) in MENU {
                    rows.push((label.to_vec(), true));
                }
                cursor = Some(self.cursor);
                footer.extend_from_slice(b"Enter: choose   X: close");
            }
            Screen::Misc => {
                // The original's own list (`ov_002::02166168`): the title and the nine labels
                // of `str_tm`, the selected row's description in the footer. The seven entries
                // this build does not model draw greyed (`draw_rows`' `enabled`).
                let title_line = self.misc_message(super::misc_line::TITLE);
                title.extend_from_slice(if title_line.is_empty() {
                    b"Misc.".as_slice()
                } else {
                    &title_line
                });
                let misc = self.misc_rows();
                for (label, enabled, _) in &misc {
                    // Allocate Skill Points and Quick Save are the rows `misc_rows` enables.
                    rows.push((label.clone(), *enabled));
                }
                cursor = Some(self.cursor);
                let mut description = misc
                    .get(self.cursor)
                    .map(|(_, _, description)| description.clone())
                    .unwrap_or_default();
                // The file writes the typographic apostrophe and comma as glyph tags; this
                // window draws bytes, so they become their ASCII forms.
                replace_tag(&mut description, b"<1>", b"'");
                replace_tag(&mut description, b"<,>", b",");
                footer = description;
            }
            Screen::SkillUp => {
                let view = self.skillup_view();
                title = view.title;
                rows = view.rows;
                cursor = Some(view.cursor);
                footer = view.footer;
            }
            Screen::Tactics => {
                let view = self.tactics_view(party);
                title = view.title;
                rows = view.rows;
                cursor = Some(view.cursor);
                footer = view.footer;
            }
            Screen::QuestList => {
                title.extend_from_slice(b"Quest List");
                let quests = self.quest_rows();
                if quests.is_empty() {
                    rows.push((
                        b"(no offered, accepted or completed quests)".to_vec(),
                        false,
                    ));
                } else {
                    footer = quests
                        .get(self.cursor)
                        .map(|(_, _, footer)| footer.clone())
                        .unwrap_or_default();
                    rows = quests
                        .into_iter()
                        .map(|(label, enabled, _)| (label, enabled))
                        .collect();
                    cursor = Some(self.cursor);
                }
            }
            Screen::Records => {
                title.extend_from_slice(b"Battle Records");
                rows = self.records_rows();
                cursor = Some(self.cursor);
                footer.extend_from_slice(b"Enter: open   X: back");
            }
            Screen::Bestiary => {
                title.extend_from_slice(b"Defeated Monster List");
                rows = self.bestiary_rows();
                if let Some(entry) = self
                    .record_data
                    .as_ref()
                    .and_then(|data| data.entry(self.cursor as u16 + 1))
                {
                    footer = entry.name.clone();
                }
                cursor = Some(self.cursor);
                footer.extend_from_slice(b"   Enter: details   X: back");
            }
            Screen::BestiaryDetail => {
                title.extend_from_slice(
                    format!(
                        "Bestiary {}{}",
                        self.selected_bestiary,
                        if self.bestiary_page { "  (2)" } else { "" }
                    )
                    .as_bytes(),
                );
                rows = self.bestiary_detail_rows();
                cursor = None;
                footer = self.bestiary_description();
                if self.bestiary_has_second_page() {
                    footer.extend_from_slice(b"   Enter: page 2/1");
                }
            }
            Screen::Vocation => {
                let view = self.vocation_view(party);
                title = view.title;
                rows = view.rows;
                cursor = Some(view.cursor);
                footer = view.footer;
            }
            // Patty's screen is its own window: lines, the menu or a list ([`partners`]).
            Screen::Party => return Some(self.partners_quads(atlas, font, party)),
            Screen::Alchemy => {
                let view = self.alchemy_view.as_ref();
                match view.map(|view| view.stage.clone()) {
                    Some(super::alchemy::Stage::Detail(number)) => {
                        title = self.alchemy_detail_title(number);
                        rows = self.alchemy_detail_rows(party, number);
                        footer = self.alchemy_detail_footer(party, number);
                        cursor = None;
                    }
                    _ => {
                        title.extend_from_slice(b"Alchenomicon");
                        rows = self.alchemy_rows();
                        cursor = view.map(|view| view.cursor);
                        footer.extend_from_slice(
                            format!("{} recipes   Enter: details   X: close", rows.len())
                                .as_bytes(),
                        );
                    }
                }
            }
            Screen::Items => {
                title.extend_from_slice(
                    format!("Items  bag {}  gold {}", self.bag_rows(party), party.gold).as_bytes(),
                );
                let sources = self.item_sources(party);
                let bag_rows = self.bag_rows(party);
                for (index, source) in sources.iter().enumerate() {
                    let label = match *source {
                        Source::Bag(item) => {
                            let stack = party
                                .bag
                                .slots()
                                .iter()
                                .find(|stack| stack.item == Some(item));
                            let quantity = stack.map_or(0, |stack| stack.quantity);
                            let mut label = self.item_name(item);
                            label.extend_from_slice(format!("  x{quantity}").as_bytes());
                            label
                        }
                        Source::Held(slot) => {
                            let item = party
                                .members
                                .first()
                                .and_then(|member| member.held_items[slot])
                                .unwrap_or(0);
                            let mut label = self.item_name(item);
                            label.extend_from_slice(format!("  (held {})", slot + 1).as_bytes());
                            label
                        }
                    };
                    let _ = index;
                    let _ = bag_rows;
                    rows.push((label, true));
                }
                if rows.is_empty() {
                    rows.push((b"(empty)".to_vec(), false));
                }
                cursor = Some(self.cursor);
                footer.extend_from_slice(b"Enter: use  H: hold  T: take  X: back");
            }
            Screen::HeldSlots => {
                let item = self.held_item.unwrap_or(0);
                title.extend_from_slice(b"Hold ");
                title.extend_from_slice(&self.item_name(item));
                title.extend_from_slice(b" in...");
                for slot in 0..HELD_ITEMS {
                    let held = party
                        .members
                        .first()
                        .and_then(|member| member.held_items[slot]);
                    let mut label = format!("Slot {}  ", slot + 1).into_bytes();
                    match held {
                        Some(item) => {
                            label.extend_from_slice(&self.item_name(item));
                            rows.push((label, false));
                        }
                        None => {
                            label.extend_from_slice(b"empty");
                            rows.push((label, true));
                        }
                    }
                }
                cursor = Some(self.cursor);
                footer.extend_from_slice(b"Enter: hold here   X: back");
            }
            Screen::Equip => {
                title.extend_from_slice(b"Equipment");
                let equipment = party.members.first().map(|member| member.equipment);
                for (slot, label) in SLOTS {
                    let item = equipment.and_then(|equipment| equipment.get(slot));
                    let mut row = label.to_vec();
                    row.extend_from_slice(b": ");
                    match item {
                        Some(item) => row.extend_from_slice(&self.item_name(item)),
                        None => row.extend_from_slice(b"(none)"),
                    }
                    rows.push((row, true));
                }
                cursor = Some(self.cursor);
                footer.extend_from_slice(b"Enter: choose   X: back");
            }
            Screen::EquipChoice(slot) => {
                title.extend_from_slice(b"Choose ");
                title.extend_from_slice(
                    SLOTS
                        .iter()
                        .find(|(candidate, _)| *candidate == slot)
                        .map_or(b"?", |(_, label)| *label),
                );
                for choice in self.equip_choices(party, slot) {
                    match choice {
                        Some(item) => {
                            let name = self.item_name(item);
                            let stack = party
                                .bag
                                .slots()
                                .iter()
                                .find(|stack| stack.item == Some(item));
                            let mut label = name;
                            if let Some(stack) = stack {
                                label
                                    .extend_from_slice(format!("  x{}", stack.quantity).as_bytes());
                            }
                            rows.push((label, true));
                        }
                        None => rows.push((b"Take it off".to_vec(), true)),
                    }
                }
                cursor = Some(self.cursor);
                footer.extend_from_slice(b"Enter: equip   X: back");
            }
            Screen::Stats => {
                let index = self.cursor.min(party.members.len().saturating_sub(1));
                title.extend_from_slice(b"Attributes");
                if let Some(member) = party.members.get(index) {
                    let mut line = self.name(index);
                    line.extend_from_slice(
                        format!(
                            "  Lv{}  HP {}/{}  MP {}/{}",
                            member.level(),
                            member.hp,
                            member.max_hp,
                            member.mp,
                            member.max_mp
                        )
                        .as_bytes(),
                    );
                    rows.push((line, true));
                    if let Some(data) = &self.data {
                        let fighter = member.fighter(&data.items, &data.params);
                        rows.push((
                            format!("ATK {}  DEF {}", fighter.attack, fighter.defence).into_bytes(),
                            false,
                        ));
                        rows.push((
                            format!("AGI {}  DFT {}", fighter.agility, fighter.deftness)
                                .into_bytes(),
                            false,
                        ));
                        rows.push((
                            format!(
                                "MGT {}  MDG {}",
                                fighter.magical_might, member.stats.magical_mending
                            )
                            .into_bytes(),
                            false,
                        ));
                    }
                }
                footer.extend_from_slice(b"Up/Down: member   X: back");
            }
            Screen::Spells => {
                let spells = self.spells(party);
                let zoom = self.zoom_row(party);
                title.extend_from_slice(if zoom.is_some() {
                    b"Spells".as_slice()
                } else {
                    b"Healing spells".as_slice()
                });
                if spells.is_empty() && zoom.is_none() {
                    rows.push((b"(none learned)".to_vec(), false));
                }
                for (action, cost, usable) in spells {
                    let mut label = self
                        .data
                        .as_ref()
                        .and_then(|data| data.lines.get(&action))
                        .map(|lines| lines.name.clone())
                        .unwrap_or_else(|| format!("#{action}").into_bytes());
                    label.extend_from_slice(format!("  MP {cost}").as_bytes());
                    rows.push((label, usable));
                }
                if let Some((action, cost, usable)) = zoom {
                    let mut label = self
                        .data
                        .as_ref()
                        .and_then(|data| data.lines.get(&action))
                        .map(|lines| lines.name.clone())
                        .unwrap_or_else(|| b"Zoom".to_vec());
                    label.extend_from_slice(format!("  MP {cost}").as_bytes());
                    rows.push((label, usable));
                }
                cursor = Some(self.cursor);
                footer.extend_from_slice(b"Enter: cast   X: back");
            }
            Screen::Zoom => {
                title = self.zoom_title();
                for (label, _) in &self.zoom_list {
                    rows.push((label.clone(), true));
                }
                cursor = Some(self.cursor);
                footer.extend_from_slice(b"Enter: cast   X: back");
            }
            Screen::Starflight => {
                title = self.starflight_title();
                for label in self.starflight_rows() {
                    rows.push((label, true));
                }
                cursor = Some(self.cursor);
                footer.extend_from_slice(b"Enter: choose   X: close");
            }
            Screen::Targets => {
                title.extend_from_slice(b"On whom?");
                for (index, member) in party.members.iter().enumerate() {
                    let mut label = self.name(index);
                    label.extend_from_slice(
                        format!("  HP {}/{}", member.hp, member.max_hp).as_bytes(),
                    );
                    rows.push((label, member.hp > 0));
                }
                cursor = Some(self.cursor);
                footer.extend_from_slice(b"Enter: choose   X: back");
            }
            Screen::Shop => {
                title.extend_from_slice(
                    format!(
                        "Shop {}  {}  gold {}",
                        self.shop_number,
                        match self.shop_mode {
                            ShopMode::Buy => "Buy",
                            ShopMode::Sell => "Sell",
                        },
                        party.gold
                    )
                    .as_bytes(),
                );
                for (label, _) in self.shop_rows(party) {
                    rows.push((label, true));
                }
                if rows.is_empty() {
                    rows.push((b"(empty)".to_vec(), false));
                }
                cursor = Some(self.cursor);
                footer.extend_from_slice(b"Enter: trade   Left/Right: buy/sell   X: leave");
            }
            Screen::Inn => {
                let price = self
                    .inn
                    .as_ref()
                    .map_or(0, |inn| inn::price(inn.per_head, party));
                title.extend_from_slice(
                    format!("Inn  {} gold  {} beds", price, inn::living(party)).as_bytes(),
                );
                if let Some(inn) = &self.inn {
                    for choice in &inn.labels {
                        rows.push((choice.clone(), true));
                    }
                }
                cursor = Some(self.cursor);
                footer.extend_from_slice(b"Enter: choose   X: leave");
            }
            Screen::Church => {
                title.extend_from_slice(b"Church");
                if let Some(church) = &self.church {
                    for service in &church.services {
                        let label = church
                            .messages
                            .get(&service.label())
                            .cloned()
                            .unwrap_or_else(|| format!("{service:?}").into_bytes());
                        rows.push((label, true));
                    }
                }
                cursor = Some(self.cursor);
                footer.extend_from_slice(b"Enter: choose   X: leave");
            }
            Screen::ChurchMembers => {
                let service = self.church_service();
                title.extend_from_slice(
                    format!("{}: on whom?", service.map_or("?", |s| service_name(s))).as_bytes(),
                );
                for (index, member) in party.members.iter().enumerate() {
                    let mut label = self.name(index);
                    if member.hp == 0 {
                        label.extend_from_slice(b"  (dead)");
                    }
                    let status = self.statuses.get(index).copied().unwrap_or_default();
                    if status.poisoned {
                        label.extend_from_slice(b"  (poisoned)");
                    }
                    if status.cursed {
                        label.extend_from_slice(b"  (cursed)");
                    }
                    rows.push((label, true));
                }
                cursor = Some(self.cursor);
                footer.extend_from_slice(b"Enter: choose   X: back");
            }
            Screen::ChurchConfirm => {
                let cure = self.church.as_ref().and_then(|church| church.cure);
                if let Some((service, _, price)) = cure {
                    title.extend_from_slice(
                        format!("{}: {price} gold", service_name(service)).as_bytes(),
                    );
                }
                rows.push((b"Yes".to_vec(), true));
                rows.push((b"No".to_vec(), true));
                cursor = Some(self.church.as_ref().map_or(0, |church| church.confirm));
                footer.extend_from_slice(b"Enter: answer   X: back");
            }
            Screen::Confession => return Some(self.confession_quads(atlas, font, party)),
            Screen::Bank => return Some(self.bank_quads(atlas, font, party)),
            Screen::Notice => {}
            Screen::Priest => {}
        }
        Some(draw_rows(atlas, font, &title, &rows, cursor, &footer))
    }

    /// The bytes a notice draws: `<val_n>`, the target and the vocation label replaced; an
    /// unresolved tag remains visible rather than pretending a name is known.
    pub(super) fn resolved_notice_text(&self, notice: &Notice) -> Vec<u8> {
        let mut text = substitute_values(&notice.text, &notice.values);
        if let Some(target) = &notice.target {
            replace_tag(&mut text, b"<TARGET>", target);
            replace_tag(&mut text, b"<TARGET0>", target);
            replace_tag(&mut text, b"<Target0>", target);
        }
        if let Some(vocation) = &notice.vocation {
            replace_tag(&mut text, b"<STR_2>", vocation);
            replace_tag(&mut text, b"<str_2>", vocation);
        }
        text
    }

    /// A notice: the facility's own line laid out with the font, with the `<val_n>` values
    /// substituted; an application message is drawn the same way.
    fn notice_quads(&self, atlas: &Atlas, font: &Font<'_>) -> Vec<Quad> {
        let mut out = Vec::new();
        atlas.window(WINDOW, crate::talk::FILL, &mut out);
        let Some(notice) = &self.notice else {
            return out;
        };
        let text = self.resolved_notice_text(notice);
        let lines = glyph_lines(font, &text, WINDOW[2] - 2 * MARGIN[0]);
        for (index, line) in lines.iter().take(VISIBLE_ROWS).enumerate() {
            let y = WINDOW[1] + MARGIN[1] + 20 + index as i32 * ROW;
            atlas.text(line, WINDOW[0] + MARGIN[0], y, WHITE, &mut out);
        }
        let footer = if notice.next == super::NoticeNext::StarflightQuestion {
            b"Enter: yes   X: no".as_slice()
        } else {
            b"Enter: continue".as_slice()
        };
        atlas_text(
            atlas,
            font,
            footer,
            WINDOW[0] + MARGIN[0],
            WINDOW[1] + WINDOW[3] - MARGIN[1] - 8,
            GREY,
            &mut out,
        );
        out
    }

    /// The Confession, in the DS's own layout (`func_ov003_02159d0c`): the `str_ch` line's
    /// current page in the field's message window, the church's service list, the party's
    /// status and the purse beside it, and the answer window over the list's right end on a
    /// question's last page. The rectangles are the capture's measurements
    /// (`CONFESSION_*`); the line's window is `crate::talk::WINDOW`.
    fn confession_quads(&self, atlas: &Atlas, font: &Font<'_>, party: &Party) -> Vec<Quad> {
        let mut out = Vec::new();
        let Some((_, text)) = self.confession_line_text() else {
            return out;
        };
        let state = self.confession.as_ref();
        let step = state.map_or(ConfessionStep::Greeting, |state| state.step);
        let width = crate::talk::WINDOW[2] - 2 * crate::talk::TEXT_MARGIN[0];
        let words = confession_words(text);
        let pages = glyph_pages(font, &words, width);
        let page = state.map_or(0, |state| state.page).min(pages.len() - 1);
        if step.keeps_party() {
            self.confession_list_quads(atlas, font, &mut out);
            confession_status_quads(atlas, font, party, &mut out);
            confession_purse_quads(atlas, font, party, &mut out);
        }
        atlas.window(crate::talk::WINDOW, crate::talk::FILL, &mut out);
        // The box holds three rows: a page that outgrew it leaves its last three, the state the
        // DS's own scroll leaves the window in (`State::Scroll`, `dq9_core::talk`).
        let lines = &pages[page];
        let first = lines.len().saturating_sub(CONFESSION_ROWS);
        for (row, line) in lines[first..].iter().enumerate() {
            let y = crate::talk::WINDOW[1]
                + crate::talk::TEXT_MARGIN[1]
                + row as i32 * crate::talk::LINE_HEIGHT;
            atlas.text(
                line,
                crate::talk::WINDOW[0] + crate::talk::TEXT_MARGIN[0],
                y,
                WHITE,
                &mut out,
            );
        }
        if step.asks() && page + 1 == pages.len() {
            confession_answer_quads(atlas, font, state.map_or(0, |state| state.choice), &mut out);
        } else {
            // The line waits for a key (`MsgWin`'s wait arrow, `dq9-render`'s sprite at the
            // message window's corner).
            let (w, h) = atlas.arrow_size();
            atlas.arrow(
                crate::talk::WINDOW[0] + crate::talk::WINDOW[2] - 8 - w as i32,
                crate::talk::WINDOW[1] + crate::talk::WINDOW[3] - 6 - h as i32,
                &mut out,
            );
        }
        out
    }
    /// The church's service list, up for the whole Confession and closed by 1090: its six
    /// rows, the chosen one in the DS's orange.
    fn confession_list_quads(&self, atlas: &Atlas, font: &Font<'_>, out: &mut Vec<Quad>) {
        atlas.window(CONFESSION_LIST, crate::talk::FILL, out);
        let Some(church) = &self.church else {
            return;
        };
        for (row, service) in church.services.iter().enumerate() {
            let y = CONFESSION_LIST[1] + 3 + row as i32 * 15;
            if row == self.cursor {
                out.push(atlas.solid(
                    [CONFESSION_LIST[0] + 3, y - 1, CONFESSION_LIST[2] - 6, 14],
                    ORANGE,
                ));
            }
            let label = church
                .messages
                .get(&service.label())
                .cloned()
                .unwrap_or_else(|| format!("{service:?}").into_bytes());
            let fitted = fit(font, &label, CONFESSION_LIST[2] - 14);
            atlas_text(atlas, font, &fitted, CONFESSION_LIST[0] + 7, y, WHITE, out);
        }
    }
    /// The church in mode 2: the priest's line in the same window as a notice, no title and
    /// no menu; a key ends the visit (`func_ov003_0215af9c`, states 10 and 11).
    fn priest_quads(&self, atlas: &Atlas, font: &Font<'_>) -> Vec<Quad> {
        let mut out = Vec::new();
        atlas.window(WINDOW, crate::talk::FILL, &mut out);
        let Some(priest) = &self.priest else {
            return out;
        };
        let lines = glyph_lines(font, &priest.text, WINDOW[2] - 2 * MARGIN[0]);
        for (index, line) in lines.iter().take(VISIBLE_ROWS).enumerate() {
            let y = WINDOW[1] + MARGIN[1] + index as i32 * ROW;
            atlas.text(line, WINDOW[0] + MARGIN[0], y, WHITE, &mut out);
        }
        let footer = b"Enter: continue";
        atlas_text(
            atlas,
            font,
            footer,
            WINDOW[0] + MARGIN[0],
            WINDOW[1] + WINDOW[3] - MARGIN[1] - 8,
            GREY,
            &mut out,
        );
        out
    }
}
