//!
//! The rules are the ones already written in `dq9_core::facility` (prices and effects) and
//! `dq9_core::party` (the bag, held slots, equipment); this module is the application side:
//! the ROM tables the windows read, the cursors and the transfer of what a command does into
//! the party. The windows are laid out in the field message window's geometry
//! (`crate::talk::WINDOW`) on the screen the field does not use; that layout is a
//! **[hypothesis]**, except the Confession's, measured on the DS (`docs/app/field-menu.md`,
//! § "The Confession's screen": the list, the status window, the purse and the answer window
//! beside the field's own message window, drawn on the field's screen).
//!
//! A talk line's `<INN=n>`, `<CHURCH=n>`, `<SHOP=n>` or `<BANK>` tag ([`crate::talk::ServiceTag`]) opens
//! the screen of that number once the message window closes. The conversation's end is held
//! back until the screen is over ([`crate::talk::Talk::finish_service`]), so trigger event 1
//! and the talk counters keep the order the game's talk task gives them.
//!
//! The church's Confession is the one facility that writes. Its state 3 (`ov_003::02159d0c`)
//! runs on the church file's own lines: "Yes" to 1010 returns [`Effect::Save`], the application
//! writes the live state into the save's current normal slot (`App::confess`), and 1011 then
//! 1013 follow; "No" walks through 1012/1015 and ends the adventure with 110, which the port
//! turns into the end of the session (`Services::take_end_session`). Nothing of it belongs to
//! the cures' 1061/1062/1063/1070.
//!
//! Using an item or a spell runs the game's action on a party member with
//! `dq9_core::battle::resolve_action`: the same range table, the same MP cost and the same
//! healing cap as a battle. An item is taken from the source the player chose (a bag stack or
//! the held slot) only when the action executed **and changed something**
//! (`battle::item::effect_applied`): the battle's `ResolveAction` gates its held-item helper on
//! its applied counter, and the field menu does the same — its action applier
//! `func_ov002_021536ec` returns whether a handler reported a change, and only that result lets
//! `func_ov002_0215a7b4` spend the copy (bag or held slot; the held slot also needs the
//! record's `+0x08` bit 19, `func_020ddb20`). A herb on a full-HP member is therefore kept.

mod actions;
mod alchemy;
mod bank;
pub(crate) mod containers;
mod draw;
mod open;
mod partners;
mod quest_list;
mod records;
mod skillup;
pub(crate) mod starflight;
mod tables;
mod tactics;
mod transfer;
mod vocation;
mod zoom;
use self::actions::{heal_targets, step_living};
use self::open::inn_labels;
use self::tables::{equipment_messages, item_rules};

use std::collections::BTreeMap;

use anyhow::Result;
use dq9_core::battle::{Random, Reach};
use dq9_core::facility::church::{self, ChurchError, MemberStatus, Service};
use dq9_core::facility::inn::{self, Choice as InnChoice};
use dq9_core::party::{HELD_ITEMS, Party};
use dq9_core::state::DayClock;
use dq9_formats::facility::inn_church::{church_line, inn_line};
use dq9_formats::facility::shop::{ItemPrices, ShopTable};
use dq9_formats::save::EquipSlot;

use crate::app::status;
use crate::battle::data::Data;
use crate::talk::Button;

pub use transfer::{bag_to_held, equip, held_to_bag};

/// The screen of the 256×192 DS display the menu uses **[hypothesis]**: the field's message
/// window rectangle, grown to the screen.
const WINDOW: [i32; 4] = [4, 4, 248, 184];
const MARGIN: [i32; 2] = [12, 10];
const ROW: i32 = 18;
const VISIBLE_ROWS: usize = 7;
const WHITE: [f32; 4] = [1.0; 4];
const GREY: [f32; 4] = [0.55, 0.55, 0.6, 1.0];

/// What a pressed command changed outside the menu.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Effect {
    #[default]
    None,
    /// The inn moved the day clock: the application follows with its lighting.
    Clock,
    /// The church's Confession said "Yes": the application writes the adventure log and
    /// reports back through [`Services::confession_written`].
    Save,
    /// The field menu's Misc. → Quick Save said "Yes": the application writes the suspend
    /// slot (`ov_002::02169efc`, `docs/re/save.md` § "The suspend slot") and reports back
    /// through [`Services::quick_save_done`] or [`Services::quick_save_refused`].
    Suspend,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Screen {
    #[default]
    Closed,
    Menu,
    Items,
    HeldSlots,
    Equip,
    EquipChoice(EquipSlot),
    Stats,
    Spells,
    /// The Zoom destination list (`ov_002::0215f224`, "To where?"): the learned places.
    Zoom,
    /// The Starflight Express conductors' stop list (`ov_017::021a8614`/`021a86d0`).
    Starflight,
    /// The field menu's Misc. list (`ov_002::02166168`): the nine entries of the original,
    /// of which only Tactics, Allocate Skill Points and Quick Save are modelled.
    Misc,
    /// Misc. → Allocate Skill Points (`ov_013`): the leader's pool spent on the five trees of
    /// the vocation ([`skillup`]).
    SkillUp,
    /// Misc. → Tactics (`ov_002::02166168`, entry code 1): the members, then the six tactics of
    /// one ([`tactics`]).
    Tactics,
    /// Misc. → Quest List (`ov_002::02166168`, entry code 6, `ov_004::02166198`): the quests
    /// the save has in a state, in `questidtbl.bin`'s order, with the selected description.
    QuestList,
    /// Field menu → Battle Records (`ov_008`, the counters of `GameState+0x7540`).
    Records,
    /// Battle Records → Defeated Monster List (`ov_014`, the save's 308 bestiary entries).
    Bestiary,
    /// One bestiary entry's detail page (`ov_014::02185c90`).
    BestiaryDetail,
    Targets,
    Shop,
    Inn,
    Church,
    /// The bank a talk line's `<BANK>` opens ([`bank`]): the greeting, the menu, an amount
    /// window and the answers (`ov_003::02168438`).
    Bank,
    ChurchMembers,
    ChurchConfirm,
    /// The church's Confession: its own lines and the "Yes"/"No" answers between them
    /// (`func_ov003_02159d0c`, state 3).
    Confession,
    /// The church in mode 2 after a wipe-out: the priest's line 1082, no menu.
    Priest,
    /// Alltrades Abbey's vocation screen (`ov_003::02154af4`, [`vocation`]): the member, the
    /// twelve vocations and a revocation.
    Vocation,
    /// Patty's Party Planning Place (`<LUIDA>`, service `0x17`, [`partners`]): call a standby
    /// character up, drop a member off, or leave.
    Party,
    /// The Krak Pot's Alchenomicon (`<RENKIN>`, overlay 6, [`alchemy`]): the recipe list, a
    /// recipe's ingredient counts and the craft.
    Alchemy,
    Notice,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum ShopMode {
    #[default]
    Buy,
    Sell,
}

/// Where an item a command uses comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Source {
    Bag(u16),
    Held(usize),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Pending {
    Item(Source),
    Spell { action: u16, cost: u8 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NoticeNext {
    /// Back to what was on screen.
    Return,
    /// After an inn's paid stay: line 1011, then the screen closes.
    Rested,
    /// Nothing more: the facility closes.
    Close,
    /// The Quick Save's question (message 4700): "Yes" asks for [`Effect::Suspend`], "No"
    /// returns to the Misc. list (`ov_002::02169efc`, state 0).
    QuickSave,
    /// The Starflight Express same-stop question (line 101/201): Confirm is Yes, Cancel No.
    StarflightQuestion,
    /// Line 102/202 was dismissed: leave the same-stop travel for the next fixed step.
    StarflightDepart,
}

#[derive(Debug, Clone)]
struct Notice {
    /// The line of the facility's file, and the `<val_n>` values it wants.
    text: Vec<u8>,
    values: Vec<(u8, u32)>,
    next: NoticeNext,
    return_screen: Screen,
    /// The member a church line's `<Target0>` names, when it has one.
    target: Option<Vec<u8>>,
    /// The vocation label a divination line's `<str_2>` names, when the church file has it.
    vocation: Option<Vec<u8>>,
}

#[derive(Debug, Clone)]
struct InnState {
    /// `<INN=n>`'s file, by message number.
    messages: BTreeMap<u16, Vec<u8>>,
    /// The price a head (message 10000).
    per_head: u32,
    /// The choices the labels name, frozen together with them so a row cannot mean another.
    choices: Vec<InnChoice>,
    /// The labels the menu offers at the current time of day (Stay, Rest, Cancel by day;
    /// Stay and Cancel at night).
    labels: Vec<Vec<u8>>,
}

#[derive(Debug, Clone)]
struct ChurchState {
    /// `<CHURCH=n>`'s file, by message number.
    messages: BTreeMap<u16, Vec<u8>>,
    /// The services whose label is not empty, in menu order.
    services: Vec<Service>,
    /// The service row the church menu was on, restored when a notice returns.
    cursor: usize,
    /// The service the member list is asking about.
    selected: Option<Service>,
    /// The cure being paid for, with the member it is asked of.
    cure: Option<(Service, usize, u32)>,
    member: usize,
    confirm: usize,
}

/// The church's mode 2 (`func_ov003_02158e94`, state 10): one line, then the visit ends.
#[derive(Debug, Clone)]
struct PriestState {
    /// The line of `str_ch<voice - 1>` (message 1082).
    text: Vec<u8>,
}

/// The Confession's lines in the European `str_ch0` (`dq9re msg`, `build/evidence/v3-save-menu`).
/// The cure prices and "back to the menu" lines (1061, 1062, 1063, 1070) belong to the other
/// services: the Confession never shows them. The numbers are the ones the overlay's state 3
/// loads (`ov_003::02159d0c`): `iRam0215a594` 1010, `100`, `uRam0215a5a0` 1011 and `+2` 1013,
/// `0x3f4`/`0x3f5` 1012/1013, `uRam0215a5a4` 1015, `0x3f8` 1016, `uRam0215a5ac` 1014,
/// `0x6e` 110, `uRam0215a5b0` 1090.
mod confession_line {
    /// "Saving adventure log. Do not turn the power OFF or remove the DS Game Card!" — shown
    /// while `Save_WriteStep` runs.
    pub const SAVING: u16 = 100;
    /// "Bless you, my child. Please turn the power OFF." — the end of the adventure.
    pub const POWER_OFF: u16 = 110;
    /// The greeting: confess, and permit the recording (the base the `+8` guest variant
    /// starts from; 1018 is not modelled, no link session exists here).
    pub const GREETING: u16 = 1010;
    /// "I have successfully recorded your adventure log."
    pub const RECORDED: u16 = 1011;
    /// "You would prefer not to create a record of your adventure? Very well…"
    pub const REFUSED: u16 = 1012;
    /// "Do you intend to continue on your adventure at this point, my child?"
    pub const CONTINUE: u16 = 1013;
    /// The priest's blessing as the adventure ends.
    pub const RESTING: u16 = 1014;
    /// "You intend to take a rest from your adventures without recording… Are you sure?"
    pub const REST_UNSURE: u16 = 1015;
    /// The greeting again, after "No" to the rest (the file's copy of 1010's words).
    pub const GREETING_AGAIN: u16 = 1016;
    /// "May the Almighty be with you. I hope to see you in our church again soon."
    pub const FAREWELL: u16 = 1090;
}

/// Where the Confession is: a line, then the answer that line takes (`ov_003::02159d0c`'s
/// substates 0 to 7). The three question steps draw the Yes/No window.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum ConfessionStep {
    /// 1010: permit the recording. Yes writes the log, No shows 1012.
    #[default]
    Greeting,
    /// 100 while the log is written; a key goes on to 1011 or to the refusal's reason.
    Saving,
    /// 1011, the log was recorded; a key asks 1013.
    Recorded,
    /// 1012, the refusal to record; a key asks 1013.
    Refused,
    /// 1013: continue the adventure? Yes farewells, No offers the rest.
    Continue,
    /// 1015: rest without recording? It opens on No (its `func_ov003_0215bf18` argument is 1);
    /// Yes ends the adventure, No shows 1016.
    Rest,
    /// 1016, the greeting's words again as a **question** (state 5's No shows it and re-enters
    /// state 1): Yes writes the log, No refuses.
    Retry,
    /// 1014, the priest's blessing before the adventure ends.
    Resting,
    /// 110, "Please turn the power OFF": the port ends the session here.
    PowerOff,
    /// 1090, the farewell; the visit ends.
    Farewell,
}

impl ConfessionStep {
    /// The `str_ch` message the step shows.
    fn line(self) -> u16 {
        match self {
            Self::Greeting => confession_line::GREETING,
            Self::Saving => confession_line::SAVING,
            Self::Recorded => confession_line::RECORDED,
            Self::Refused => confession_line::REFUSED,
            Self::Continue => confession_line::CONTINUE,
            Self::Rest => confession_line::REST_UNSURE,
            Self::Retry => confession_line::GREETING_AGAIN,
            Self::Resting => confession_line::RESTING,
            Self::PowerOff => confession_line::POWER_OFF,
            Self::Farewell => confession_line::FAREWELL,
        }
    }

    /// Whether the line waits for a Yes/No answer rather than a key (`func_ov003_0215bf18`).
    fn asks(self) -> bool {
        matches!(
            self,
            Self::Greeting | Self::Continue | Self::Rest | Self::Retry
        )
    }

    /// The row the answer window opens on: `func_ov003_0215bf18`'s `param_2`, the window's
    /// preselected label (`func_020e29a8`, `+0x16` → the highlighted `+0x14`). States 1 and 4
    /// pass 0 (Yes), states 5 and 6 pass 1 (No) — the destructive "rest" questions.
    fn first_row(self) -> usize {
        match self {
            Self::Rest => 1,
            _ => 0,
        }
    }

    /// The service list, the status window and the purse stay up for this line: the DS closes
    /// them for 1090 (`ds-farewell.png`) and 1014/110 show on their own (`ds-resting.png`,
    /// `ds-power-off.png`).
    fn keeps_party(self) -> bool {
        !matches!(self, Self::Farewell | Self::Resting | Self::PowerOff)
    }
}

/// The Confession's state (`ov_003::02159d0c`'s fields `+0x580` and `+0x582`).
#[derive(Debug, Clone)]
struct ConfessionState {
    step: ConfessionStep,
    /// The answer cursor: row 0 is Yes and row 1 No (`func_ov003_0215a740` pays on
    /// `iVar5 == 0`).
    choice: usize,
    /// The `<PAGE>` of the line on show, from 0, and how many the line holds
    /// ([`confession_pages`]). The question's window takes a key on the last page only: the
    /// action key first leaves 1010's first page for the one that asks
    /// (`ds-greeting-2.png` → `ds-greeting-question.png`).
    page: usize,
    pages: usize,
    /// What the application's write reported, kept until the "Saving adventure log" line is
    /// left. `None` until `Effect::Save` is answered.
    written: Option<Result<(), String>>,
}

/// The pages of a `str_ch` line: its `<PAGE>` breaks (`0xFF0C`/`0xFF0D`, the RAF `compile`
/// reads them as tags) with the empty ones dropped. 1010, 1015 and 1016 hold one break; 1011
/// ends with a marker that leaves no page of its own — the key that ends it goes on with the
/// flow, it does not show an empty page. A marker at the start or two in a row leaves none
/// either.
fn confession_pages(text: &[u8]) -> usize {
    use dq9_formats::message::{self, Token};
    let mut pages = 0;
    let mut open = false;
    for token in message::compile(text) {
        match token {
            Token::Control {
                code: 0xFF0C | 0xFF0D,
                ..
            } => {
                if open {
                    pages += 1;
                    open = false;
                }
            }
            Token::Text(bytes) => {
                open |= bytes.iter().any(|byte| !byte.is_ascii_whitespace());
            }
            // A line break or another tag: a row or no text, never a page.
            Token::NewLine | Token::Control { .. } => {}
        }
    }
    if open {
        pages += 1;
    }
    pages.max(1)
}

/// What the equipment screen and the church read from an item's record (`itemdt_*`).
///
/// The record's `+0x08` word holds the category in its low nibble and the cursed bit at 18
/// (read: Benediction's loop tests `(word & 0x7ffff) >> 18`, `func_ov003_0215a740`; ten
/// European records carry it — 12184, 12794, 13307, 18031, 18032, 18038, 20311, 20312, 20913,
/// 21393). The vocation mask is **word 1 of the record's stats entry** (`+0x04` of the 32-byte
/// entry the record's `+0x00` indexes), the word `func_020dd4c4` (EU `0x020dd4d4`) reads at
/// `record + 4`: bits 0–11, bit `v − 1` for vocation `v`, tested for the worn armour kinds
/// (categories 2 to 7) only. Measured on the European tables: all 313 weapons and shields have
/// bits 0–11 clear, all 52 accessories `0xfff`, holy mail bit 27 (male) with 0x100 (Paladin)
/// and holy femail bit 28 (female) with the same bit.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct ItemRule {
    /// `+0x08` bits 0–3: 0 weapon, 1 shield, 2 armour, 3 legwear, 4 head, 5 arms, 6 feet,
    /// 7 accessory, 8 tools.
    category: u8,
    /// `+0x08` bit 18: the cursed bit Benediction takes off.
    cursed: bool,
    /// The stats entry's `+0x04` bits 0–11: who may wear it.
    vocations: u16,
}

/// `str_eq` 10004: "Members of this character's current vocation can't be equipped with this
/// item." — the refusal line of `func_020dd4c4`'s `0x002` bit.
const EQUIP_VOCATION_REFUSED: u16 = 10004;

/// The field menu, the facility screen and their state. One instance lives in
/// [`App`](crate::app::App); a map change or a replaced session closes it.
#[derive(Debug, Default)]
pub struct Services {
    data: Option<Box<Data>>,
    prices: Option<ItemPrices>,
    shops: Option<ShopTable>,
    /// The item records' category, cursed bit and vocation mask, by item id.
    rules: Option<BTreeMap<u16, ItemRule>>,
    /// The equipment screen's words (`data/bin/menu/str_eq.gp2`), by message number.
    equipment_messages: Option<BTreeMap<u16, Vec<u8>>>,
    /// The field menu's Misc. words (`data/bin/menu/str_tm.gp2`), by message number.
    misc: Option<BTreeMap<u16, Vec<u8>>>,
    /// The Zoom place table and ceiling line (`data/map/loola.gp2`), and its world while
    /// the field menu is open ([`zoom`]).
    zoom: Option<zoom::ZoomState>,
    /// The known Zoom destinations: bit `n` is game-wide flag `0x200 + n`.
    zoom_known: u32,
    /// The current map's Zoom kind (`0` unusable, `1` ceiling, `2` travel).
    zoom_kind: u8,
    /// A Zoom cast's map change waiting for the application's next step.
    zoom_change: Option<dq9_core::field::MapChange>,
    /// The destination list the Zoom screen opened on: the known places at that moment.
    zoom_list: Vec<(Vec<u8>, u16)>,
    /// The Starflight Express conductor table and words (`data/bin/menu/str_ark.gp2`,
    /// overlay 17), the open list and the travel waiting for the application.
    starflight_data: Option<starflight::Data>,
    starflight: Option<starflight::State>,
    starflight_world: starflight::World,
    starflight_travel: Option<starflight::Pending>,
    /// The words and vocation table of the skill-point screen, and its state while it is open.
    skillup_words: Option<Box<skillup::Words>>,
    skillup: Option<skillup::State>,
    /// The Tactics screen's list and cursor while it is open.
    tactics: Option<tactics::State>,
    screen: Screen,
    cursor: usize,
    /// The bag item waiting for its held slot.
    held_item: Option<u16>,
    pending: Option<Pending>,
    /// The screen a target list returns to.
    target_return: Screen,
    shop_mode: ShopMode,
    shop_number: u16,
    inn: Option<InnState>,
    church: Option<ChurchState>,
    confession: Option<ConfessionState>,
    /// The bank: its lines and where the visit is (`<BANK>`, [`bank`]).
    bank: Option<bank::State>,
    /// The Abbey's words and the screen while it is open (`ov_003::021560e4`, [`vocation`]).
    vocation_words: Option<Box<vocation::Words>>,
    vocation: Option<vocation::State>,
    /// Patty's words and where the visit is (`<LUIDA>`, [`partners`]).
    partners: Option<partners::State>,
    /// The recipe table and its By Name order (`data/bin/recipe.gp2`, loaded once).
    alchemy_data: Option<alchemy::Data>,
    /// The live Alchemy block entries (`GameState+0x7ac4`), snapshotted by the application
    /// before the screen opens and updated by a craft.
    alchemy: dq9_core::alchemy::Alchemy,
    /// The Alchenomicon screen's cursor, stage, quantity and message while it is open.
    alchemy_view: Option<alchemy::State>,
    /// A craft changed `alchemy` and `records`: the application takes them on the next sync.
    progress_dirty: bool,
    /// The Confession reached 110: the application ends the session once it is taken.
    end_session: bool,
    priest: Option<PriestState>,
    notice: Option<Notice>,
    statuses: Vec<MemberStatus>,
    look_dirty: bool,
    /// The party members' names as the font draws them, set by the application.
    names: Vec<Vec<u8>>,
    /// The quest list's ROM tables, loaded once by [`Services::open_menu`]: `questmsg`'s
    /// titles and descriptions plus `questorder3`'s chapter/step requirement, in
    /// `questidtbl`'s display order.
    quest_data: Option<quest_list::Data>,
    /// The live quest nibbles, set by the application before a key or a draw; the screen
    /// reads the states from this snapshot.
    quests: BTreeMap<i32, u8>,
    /// The Records/Bestiary ROM tables (loaded once with the menu).
    record_data: Option<records::Data>,
    /// The save's records counters and bestiary entries, snapshotted by the application before
    /// each key like the quest nibbles.
    records: dq9_core::records::Records,
    bestiary: dq9_core::records::Bestiary,
    /// The bestiary number the detail screen shows, and its description page (0 = `mon_trv1`,
    /// 1 = `mon_trv2`).
    selected_bestiary: u16,
    bestiary_page: bool,
}

impl Services {
    /// The menu is showing (the field must not move).
    pub fn is_open(&self) -> bool {
        self.screen != Screen::Closed
    }

    /// Whether the screen is drawn on the field's own LCD, over the 3D view, rather than on the
    /// screen the field does not use. The Confession is the DS's own lower-screen layout: its
    /// line is the field message window and the list, status and purse sit over the field
    /// (`docs/app/field-menu.md`, § "The Confession's screen"); every other facility screen
    /// keeps the port's separate screen.
    pub fn draws_over_field(&self) -> bool {
        self.screen == Screen::Confession
    }

    /// Closes whatever is open; the application then ends the facility conversation.
    pub fn close(&mut self) {
        self.screen = Screen::Closed;
        self.notice = None;
        self.priest = None;
        self.confession = None;
        self.bank = None;
        self.skillup = None;
        self.tactics = None;
        self.vocation = None;
        self.partners = None;
        self.alchemy_view = None;
        self.pending = None;
        self.held_item = None;
        self.zoom_list.clear();
        self.starflight = None;
        self.cursor = 0;
        self.cursor_reset();
    }

    /// Whether the Confession ended the session (the application then leaves its loop, 110).
    pub fn take_end_session(&mut self) -> bool {
        std::mem::take(&mut self.end_session)
    }

    /// What the application's write of the adventure log reported for the Confession's "Yes"
    /// (`Effect::Save`). The line 100 stays up until the player leaves it, then 1011 or the
    /// reason.
    pub fn confession_written(&mut self, result: Result<(), String>) {
        if let Some(confession) = &mut self.confession {
            confession.written = Some(result);
        }
    }

    fn cursor_reset(&mut self) {
        self.shop_mode = ShopMode::Buy;
    }

    /// Whether equipment changed while the menu was open.
    pub fn look_dirty(&self) -> bool {
        self.look_dirty
    }

    pub fn clear_look_dirty(&mut self) {
        self.look_dirty = false;
    }

    /// The names the rows print, from the application (`Hero`, then the saved names).
    pub fn set_names(&mut self, names: Vec<Vec<u8>>) {
        self.names = names;
    }

    fn name(&self, index: usize) -> Vec<u8> {
        self.names
            .get(index)
            .filter(|name| !name.is_empty())
            .cloned()
            .unwrap_or_else(|| format!("Member {}", index + 1).into_bytes())
    }

    fn ensure_data(&mut self, rom: &[u8]) -> Result<()> {
        if self.data.is_none() {
            self.data = Some(Box::new(Data::load(rom)?));
        }
        Ok(())
    }

    /// Loads the item records' category, cursed bit and vocation mask, and the equipment
    /// screen's words, once. The field menu needs both; the church needs the cursed bit.
    fn ensure_rules(&mut self, rom: &[u8]) -> Result<()> {
        if self.rules.is_none() {
            self.rules = Some(item_rules(rom)?);
        }
        if self.equipment_messages.is_none() {
            self.equipment_messages = Some(equipment_messages(rom)?);
        }
        Ok(())
    }

    /// Loads the Misc. screen's words (`data/bin/menu/str_tm.gp2`) once: the field menu's
    /// Misc. entry and the Quick Save's three lines (`ov_002::02166168`, `ov_002::02169efc`).
    fn ensure_misc(&mut self, rom: &[u8]) -> Result<()> {
        if self.misc.is_none() {
            let data =
                self::tables::archive_member(rom, "data/bin/menu/str_tm.gp2", "str_tm_en.nat")?;
            let table = dq9_formats::battle::text::MessageTable::parse(&data)?;
            self.misc = Some(self::tables::copy_messages(table.numbers(), |id| {
                table.message(id)
            }));
        }
        Ok(())
    }

    /// Whether the leader may wear `item`, from the item record's vocation mask
    /// (`func_020dd4c4`, EU `0x020dd4d4`): the worn armour categories 2 to 7 refuse when bit
    /// `vocation − 1` is clear, and the Guardian (0) wears anything. Weapons and shields
    /// (categories 0 and 1) go by the vocation skill trees, which this build does not hold;
    /// the level, sex and hero-only bits are not modelled either.
    fn may_wear(&self, item: u16, party: &Party) -> bool {
        let Some(rule) = self.rules.as_ref().and_then(|rules| rules.get(&item)) else {
            return true;
        };
        let Some(member) = party.members.first() else {
            return false;
        };
        if !(2..=7).contains(&rule.category) || member.vocation == 0 {
            return true;
        }
        let Some(bit) = 1u16.checked_shl(u32::from(member.vocation) - 1) else {
            return true;
        };
        rule.vocations & bit != 0
    }

    fn item_name(&self, item: u16) -> Vec<u8> {
        let Some(data) = &self.data else {
            return format!("#{item}").into_bytes();
        };
        data.item_names()
            .ok()
            .and_then(|names| names.find(item).map(|record| record.name.to_vec()))
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| format!("#{item}").into_bytes())
    }

    fn apply_levels(&self, party: &mut Party) {
        let Some(data) = &self.data else {
            return;
        };
        for member in &mut party.members {
            // `Character::apply_level_tables` fills a new game's empty maxima and calls a
            // member with 0 HP fresh; a party member a battle left at 0 HP keeps it, and the
            // wounds a menu opened on stay as they are.
            let fresh = member.max_hp == 0 && member.hp == 0;
            let (hp, mp) = (member.hp, member.mp);
            member.apply_level_tables(&data.levels);
            if !fresh {
                member.hp = hp;
                member.mp = mp;
            }
        }
    }

    /// Advances a notice without input: back to its screen, the inn's 1011 line, or the
    /// facility's close.
    fn finish_notice(&mut self, notice: Notice) {
        self.notice = None;
        match notice.next {
            NoticeNext::Return => {
                self.screen = notice.return_screen;
                if self.screen == Screen::Church {
                    self.cursor = self.church.as_ref().map_or(0, |church| church.cursor);
                }
            }
            NoticeNext::Rested => {
                if let Some(inn) = &self.inn {
                    let text = inn
                        .messages
                        .get(&inn_line::RESTED)
                        .cloned()
                        .unwrap_or_default();
                    self.notice = Some(Notice {
                        text,
                        values: Vec::new(),
                        target: None,
                        vocation: None,
                        next: NoticeNext::Close,
                        return_screen: Screen::Inn,
                    });
                } else {
                    self.close();
                }
            }
            NoticeNext::Close => self.close(),
            // A question, not a line: `press` answers it and returns the effect.
            NoticeNext::QuickSave => self.screen = notice.return_screen,
            NoticeNext::StarflightQuestion => self.screen = notice.return_screen,
            NoticeNext::StarflightDepart => self.finish_starflight_depart(),
        }
    }

    /// A command key (confirm, cancel, up, down). Left/right reach [`Services::side`].
    pub fn press(
        &mut self,
        button: Button,
        party: &mut Party,
        rng: &mut Random,
        clock: &mut DayClock,
    ) -> Effect {
        if let Some(notice) = self.notice.clone() {
            if notice.next == NoticeNext::StarflightQuestion {
                match button {
                    Button::Confirm => {
                        self.notice = None;
                        self.starflight_answer(true);
                    }
                    Button::Cancel => {
                        self.notice = None;
                        self.starflight_answer(false);
                    }
                    Button::Up | Button::Down => {}
                }
                return Effect::None;
            }
            if matches!(button, Button::Confirm) {
                // The Quick Save's question (4700): "Yes" is the write.
                if notice.next == NoticeNext::QuickSave {
                    self.notice = None;
                    self.screen = notice.return_screen;
                    return Effect::Suspend;
                }
                self.finish_notice(notice);
                return Effect::None;
            }
            if matches!(button, Button::Cancel) {
                self.notice = None;
                match notice.next {
                    // Back to the screen the notice belongs to ("No" to the Quick Save's
                    // question included).
                    NoticeNext::Return | NoticeNext::QuickSave => {
                        self.screen = notice.return_screen;
                        if self.screen == Screen::Church {
                            self.cursor = self.church.as_ref().map_or(0, |church| church.cursor);
                        }
                    }
                    NoticeNext::StarflightQuestion => {
                        self.screen = notice.return_screen;
                    }
                    // The paid/closed service has no menu to return to: X advances or closes
                    // exactly as Confirm does, so a cached menu cannot be reached.
                    NoticeNext::Rested | NoticeNext::Close | NoticeNext::StarflightDepart => {
                        self.finish_notice(notice)
                    }
                }
                return Effect::None;
            }
            return Effect::None;
        }
        match self.screen {
            Screen::Closed | Screen::Notice => Effect::None,
            Screen::Priest => {
                // State 10 waits for a key, then state 11 ends the visit (`0215af9c`).
                if matches!(button, Button::Confirm | Button::Cancel) {
                    self.close();
                }
                Effect::None
            }
            Screen::Menu => {
                let rows = MENU.len();
                match button {
                    Button::Up => self.cursor = (self.cursor + rows - 1) % rows,
                    Button::Down => self.cursor = (self.cursor + 1) % rows,
                    Button::Confirm => {
                        let (_, screen) = MENU[self.cursor.min(rows - 1)];
                        if screen == Screen::Closed {
                            self.close();
                        } else {
                            self.cursor = 0;
                            self.screen = screen;
                        }
                    }
                    Button::Cancel => self.screen = Screen::Menu,
                }
                Effect::None
            }
            Screen::Bank => {
                self.press_bank(button, party);
                Effect::None
            }
            Screen::SkillUp => self.press_skillup(button, party),
            Screen::Tactics => self.press_tactics(button, party),
            Screen::Vocation => self.press_vocation(button, party),
            Screen::Party => {
                self.press_partners(button, party);
                Effect::None
            }
            Screen::Alchemy => {
                match self.alchemy_view.as_ref().map(|view| view.stage.clone()) {
                    Some(alchemy::Stage::Detail(_)) => {
                        self.press_alchemy_detail(button, party, rng);
                    }
                    _ => self.press_alchemy_list(button, party),
                }
                Effect::None
            }
            Screen::Misc => {
                if self.cursor == misc_line::TACTICS_ROW && matches!(button, Button::Confirm) {
                    self.open_tactics(party);
                    return Effect::None;
                }
                if self.cursor == misc_line::ALLOCATE_ROW && matches!(button, Button::Confirm) {
                    self.open_skillup(party);
                    return Effect::None;
                }
                if self.cursor == misc_line::QUEST_LIST_ROW && matches!(button, Button::Confirm) {
                    self.cursor = 0;
                    self.screen = Screen::QuestList;
                    return Effect::None;
                }
                if self.cursor == misc_line::QUICK_SAVE_ROW && matches!(button, Button::Confirm) {
                    let text = self.misc_message(misc_line::ASK);
                    self.notice = Some(Notice {
                        text,
                        values: Vec::new(),
                        target: None,
                        vocation: None,
                        next: NoticeNext::QuickSave,
                        return_screen: Screen::Misc,
                    });
                    self.screen = Screen::Notice;
                    return Effect::None;
                }
                match button {
                    Button::Up => self.cursor = (self.cursor + MISC_ROWS - 1) % MISC_ROWS,
                    Button::Down => self.cursor = (self.cursor + 1) % MISC_ROWS,
                    Button::Cancel => {
                        self.cursor = MENU
                            .iter()
                            .position(|(_, screen)| *screen == Screen::Misc)
                            .unwrap_or(0);
                        self.screen = Screen::Menu;
                    }
                    // The other six entries have no handler in this build: they draw greyed
                    // and a key on them changes nothing.
                    Button::Confirm => {}
                }
                Effect::None
            }
            Screen::QuestList => {
                let rows = self.quest_rows().len().max(1);
                match button {
                    Button::Up => self.cursor = (self.cursor + rows - 1) % rows,
                    Button::Down => self.cursor = (self.cursor + 1) % rows,
                    Button::Cancel => {
                        // Back to the Misc. list on its Quest List row.
                        self.cursor = misc_line::QUEST_LIST_ROW;
                        self.screen = Screen::Misc;
                    }
                    Button::Confirm => {}
                }
                Effect::None
            }
            Screen::Records => {
                let rows = self.records_rows().len().max(1);
                match button {
                    Button::Up => self.cursor = (self.cursor + rows - 1) % rows,
                    Button::Down => self.cursor = (self.cursor + 1) % rows,
                    Button::Confirm => {
                        if self.cursor == self.records_bestiary_row() {
                            self.cursor = 0;
                            self.screen = Screen::Bestiary;
                        }
                    }
                    Button::Cancel => {
                        self.cursor = MENU
                            .iter()
                            .position(|(_, screen)| *screen == Screen::Records)
                            .unwrap_or(0);
                        self.screen = Screen::Menu;
                    }
                }
                Effect::None
            }
            Screen::Bestiary => {
                let rows = dq9_formats::records::BESTIARY_ENTRY_COUNT.max(1);
                match button {
                    Button::Up => self.cursor = (self.cursor + rows - 1) % rows,
                    Button::Down => self.cursor = (self.cursor + 1) % rows,
                    Button::Confirm => {
                        let number = self.cursor as u16 + 1;
                        if self
                            .bestiary
                            .entry(number)
                            .is_some_and(|entry| entry.known())
                        {
                            self.selected_bestiary = number;
                            self.bestiary_page = false;
                            self.cursor = 0;
                            self.screen = Screen::BestiaryDetail;
                        }
                    }
                    Button::Cancel => {
                        self.cursor = self.records_bestiary_row();
                        self.screen = Screen::Records;
                    }
                }
                Effect::None
            }
            Screen::BestiaryDetail => {
                match button {
                    Button::Confirm => {
                        if self.bestiary_has_second_page() {
                            self.bestiary_page = !self.bestiary_page;
                        }
                    }
                    Button::Cancel => {
                        self.cursor = usize::from(self.selected_bestiary.saturating_sub(1));
                        self.screen = Screen::Bestiary;
                    }
                    Button::Up | Button::Down => {}
                }
                Effect::None
            }
            Screen::Items => {
                let rows = self.item_sources(party).len().max(1);
                match button {
                    Button::Up => self.cursor = (self.cursor + rows - 1) % rows,
                    Button::Down => self.cursor = (self.cursor + 1) % rows,
                    Button::Cancel => self.screen = Screen::Menu,
                    Button::Confirm => {
                        if party.members.first().is_none_or(|member| member.hp == 0) {
                            self.show_text("You cannot act.");
                        } else if let Some(source) = self.item_source(party) {
                            if let Some(action) = self.item_action(party, source) {
                                let reach = self.action_reach(action).unwrap_or(Reach::One);
                                if matches!(reach, Reach::All | Reach::Group | Reach::Actor)
                                    && heal_targets(reach, 0, party).is_empty()
                                {
                                    self.show_text("No one can be healed.");
                                } else {
                                    self.pending = Some(Pending::Item(source));
                                    self.target_return = Screen::Items;
                                    self.cursor = 0;
                                    if matches!(reach, Reach::All | Reach::Group | Reach::Actor) {
                                        if let Some(pending) = self.pending.take() {
                                            self.apply(pending, 0, party, rng);
                                        }
                                        self.screen = Screen::Items;
                                    } else {
                                        self.screen = Screen::Targets;
                                    }
                                }
                            } else {
                                self.show_text("This item is not used from the field.");
                            }
                        }
                    }
                }
                Effect::None
            }
            Screen::HeldSlots => {
                match button {
                    Button::Up => self.cursor = (self.cursor + HELD_ITEMS - 1) % HELD_ITEMS,
                    Button::Down => self.cursor = (self.cursor + 1) % HELD_ITEMS,
                    Button::Cancel => self.screen = Screen::Items,
                    Button::Confirm => {
                        if let Some(item) = self.held_item
                            && bag_to_held(party, item, self.cursor)
                        {
                            status(&format!(
                                "item {item}: bag -> held slot {}, bag {} left",
                                self.cursor,
                                party.bag.count(item)
                            ));
                            self.held_item = None;
                            self.screen = Screen::Items;
                        }
                    }
                }
                Effect::None
            }
            Screen::Equip => {
                match button {
                    Button::Up => self.cursor = (self.cursor + 7) % 8,
                    Button::Down => self.cursor = (self.cursor + 1) % 8,
                    Button::Cancel => self.screen = Screen::Menu,
                    Button::Confirm => {
                        self.screen = Screen::EquipChoice(SLOTS[self.cursor].0);
                        self.cursor = 0;
                    }
                }
                Effect::None
            }
            Screen::EquipChoice(slot) => {
                let choices = self.equip_choices(party, slot);
                let rows = choices.len().max(1);
                match button {
                    Button::Up => self.cursor = (self.cursor + rows - 1) % rows,
                    Button::Down => self.cursor = (self.cursor + 1) % rows,
                    Button::Cancel => {
                        self.cursor = SLOTS
                            .iter()
                            .position(|(candidate, _)| *candidate == slot)
                            .unwrap_or(0);
                        self.screen = Screen::Equip;
                    }
                    Button::Confirm => {
                        let item = choices.get(self.cursor).and_then(|choice| *choice);
                        if let Some(item) = item
                            && !self.may_wear(item, party)
                        {
                            status(&format!(
                                "equip {slot:?}: item {item} refused for vocation {}",
                                party.members.first().map_or(0, |member| member.vocation)
                            ));
                            self.show_line(
                                EQUIP_VOCATION_REFUSED,
                                Vec::new(),
                                NoticeNext::Return,
                                Screen::Equip,
                            );
                            self.cursor = SLOTS
                                .iter()
                                .position(|(candidate, _)| *candidate == slot)
                                .unwrap_or(0);
                            return Effect::None;
                        }
                        if equip(party, slot, item) {
                            status(&format!(
                                "equip {slot:?}: {:?} (bag {} copies)",
                                item,
                                item.map_or(0, |item| party.bag.count(item))
                            ));
                            self.look_dirty = true;
                        }
                        self.screen = Screen::Equip;
                        self.cursor = SLOTS
                            .iter()
                            .position(|(candidate, _)| *candidate == slot)
                            .unwrap_or(0);
                    }
                }
                Effect::None
            }
            Screen::Stats => {
                let rows = party.members.len().max(1);
                match button {
                    Button::Up => self.cursor = (self.cursor + rows - 1) % rows,
                    Button::Down => self.cursor = (self.cursor + 1) % rows,
                    Button::Cancel | Button::Confirm => self.screen = Screen::Menu,
                }
                Effect::None
            }
            Screen::Spells => {
                let healing = self.spells(party);
                let zoom = self.zoom_row(party);
                let rows = (healing.len() + usize::from(zoom.is_some())).max(1);
                match button {
                    Button::Up => self.cursor = (self.cursor + rows - 1) % rows,
                    Button::Down => self.cursor = (self.cursor + 1) % rows,
                    Button::Cancel => self.screen = Screen::Menu,
                    Button::Confirm => {
                        if party.members.first().is_none_or(|member| member.hp == 0) {
                            self.show_text("You cannot act.");
                            return Effect::None;
                        }
                        let spells = self.spells(party);
                        if let Some((action, cost, enabled)) = spells.get(self.cursor) {
                            if !*enabled {
                                return Effect::None;
                            }
                            let reach = self.action_reach(*action).unwrap_or(Reach::One);
                            if heal_targets(reach, 0, party).is_empty() {
                                self.show_text("No one can be healed.");
                            } else {
                                self.pending = Some(Pending::Spell {
                                    action: *action,
                                    cost: *cost,
                                });
                                self.target_return = Screen::Spells;
                                self.cursor = 0;
                                if matches!(reach, Reach::All | Reach::Group | Reach::Actor) {
                                    if let Some(pending) = self.pending.take() {
                                        self.apply(pending, 0, party, rng);
                                    }
                                    self.screen = Screen::Spells;
                                } else {
                                    self.screen = Screen::Targets;
                                }
                            }
                        } else if let Some((_, _, enabled)) = zoom
                            && self.cursor >= spells.len()
                        {
                            if enabled {
                                self.start_zoom();
                            } else {
                                self.zoom_not_enough_mp();
                            }
                        }
                    }
                }
                Effect::None
            }
            Screen::Starflight => self.press_starflight(button),
            Screen::Zoom => self.press_zoom(button, party),
            Screen::Targets => {
                match button {
                    Button::Up => self.cursor = step_living(party, self.cursor, -1),
                    Button::Down => self.cursor = step_living(party, self.cursor, 1),
                    Button::Cancel => {
                        self.pending = None;
                        self.cursor = 0;
                        self.screen = self.target_return;
                    }
                    Button::Confirm => {
                        let Some(pending) = self.pending else {
                            self.screen = self.target_return;
                            return Effect::None;
                        };
                        let reach = match pending {
                            Pending::Spell { action, .. } => {
                                self.action_reach(action).unwrap_or(Reach::One)
                            }
                            Pending::Item(source) => {
                                let action = self.item_action(party, source);
                                action
                                    .and_then(|action| self.action_reach(action))
                                    .unwrap_or(Reach::One)
                            }
                        };
                        if heal_targets(reach, self.cursor, party).is_empty() {
                            self.show_text("They cannot be healed.");
                            return Effect::None;
                        }
                        self.pending = None;
                        self.apply(pending, self.cursor, party, rng);
                        self.cursor = 0;
                        self.screen = self.target_return;
                    }
                }
                Effect::None
            }
            Screen::Shop => {
                let mode = self.shop_mode;
                let rows = self.shop_rows(party).len().max(1);
                match button {
                    Button::Up => self.cursor = (self.cursor + rows - 1) % rows,
                    Button::Down => self.cursor = (self.cursor + 1) % rows,
                    Button::Cancel => self.close(),
                    Button::Confirm => {
                        let rows = self.shop_rows(party);
                        if let Some(item) = rows.get(self.cursor).and_then(|row| row.1) {
                            self.trade(mode, item, party);
                        }
                        let count = self.shop_rows(party).len();
                        self.cursor = self.cursor.min(count.saturating_sub(1));
                    }
                }
                Effect::None
            }
            Screen::Inn => {
                let choices = self
                    .inn
                    .as_ref()
                    .map_or_else(Vec::new, |inn| inn.choices.clone());
                let rows = choices.len().max(1);
                match button {
                    Button::Up => {
                        self.cursor = (self.cursor + rows - 1) % rows;
                        Effect::None
                    }
                    Button::Down => {
                        self.cursor = (self.cursor + 1) % rows;
                        Effect::None
                    }
                    Button::Cancel => {
                        self.show_line(inn_line::LEAVE, Vec::new(), NoticeNext::Close, Screen::Inn);
                        Effect::None
                    }
                    Button::Confirm => {
                        let Some(choice) = choices.get(self.cursor).copied() else {
                            return Effect::None;
                        };
                        let per_head = self.inn.as_ref().map_or(0, |inn| inn.per_head);
                        match choice {
                            InnChoice::Cancel => {
                                self.show_line(
                                    inn_line::LEAVE,
                                    Vec::new(),
                                    NoticeNext::Close,
                                    Screen::Inn,
                                );
                                Effect::None
                            }
                            InnChoice::Stay | InnChoice::Rest => {
                                let stay = match choice {
                                    InnChoice::Stay => inn::stay(party, clock, per_head),
                                    _ => inn::rest(party, clock, per_head),
                                };
                                let price = stay.price();
                                let living = inn::living(party);
                                if let Some(inn) = &self.inn {
                                    let choices = inn::menu(clock.phase()).to_vec();
                                    let labels = inn_labels(&inn.messages, &choices);
                                    if let Some(inn) = &mut self.inn {
                                        inn.choices = choices;
                                        inn.labels = labels;
                                    }
                                }
                                status(&format!(
                                    "inn: {:?} price {price} for {living} beds, gold {}, clock {}, members {:?}",
                                    choice,
                                    party.gold,
                                    clock.seconds(),
                                    party
                                        .members
                                        .iter()
                                        .map(|member| (
                                            member.hp,
                                            member.max_hp,
                                            member.mp,
                                            member.max_mp
                                        ))
                                        .collect::<Vec<_>>()
                                ));
                                if stay.closing_line().is_some() {
                                    // The line said as the screen goes black, then 1011.
                                    self.show_line(
                                        stay.line(),
                                        vec![(1, living), (2, price)],
                                        NoticeNext::Rested,
                                        Screen::Inn,
                                    );
                                } else {
                                    self.show_line(
                                        stay.line(),
                                        vec![(1, living), (2, price)],
                                        NoticeNext::Return,
                                        Screen::Inn,
                                    );
                                }
                                Effect::Clock
                            }
                        }
                    }
                }
            }
            Screen::Church => {
                let rows = self.church.as_ref().map_or(1, |c| c.services.len().max(1));
                match button {
                    Button::Up => {
                        self.cursor = (self.cursor + rows - 1) % rows;
                        Effect::None
                    }
                    Button::Down => {
                        self.cursor = (self.cursor + 1) % rows;
                        Effect::None
                    }
                    Button::Cancel => {
                        self.close();
                        Effect::None
                    }
                    Button::Confirm => {
                        let service_cursor = self.cursor;
                        if let Some(church) = &mut self.church {
                            church.cursor = service_cursor;
                        }
                        let Some(service) = self
                            .church
                            .as_ref()
                            .and_then(|church| church.services.get(service_cursor))
                            .copied()
                        else {
                            return Effect::None;
                        };
                        match service {
                            Service::Nothing => self.close(),
                            Service::Confession => {
                                self.confession = Some(ConfessionState {
                                    step: ConfessionStep::Greeting,
                                    choice: 0,
                                    page: 0,
                                    pages: self.confession_page_count(ConfessionStep::Greeting),
                                    written: None,
                                });
                                self.screen = Screen::Confession;
                            }
                            Service::Divination
                            | Service::Resurrection
                            | Service::Purification
                            | Service::Benediction => {
                                if let Some(church) = &mut self.church {
                                    church.selected = Some(service);
                                    church.cure = None;
                                    church.member = 0;
                                    church.confirm = 0;
                                }
                                self.cursor = 0;
                                self.screen = Screen::ChurchMembers;
                            }
                        }
                        Effect::None
                    }
                }
            }
            Screen::ChurchMembers => {
                let service = self.church_service();
                let rows = party.members.len().max(1);
                match button {
                    Button::Up => {
                        self.cursor = (self.cursor + rows - 1) % rows;
                        Effect::None
                    }
                    Button::Down => {
                        self.cursor = (self.cursor + 1) % rows;
                        Effect::None
                    }
                    Button::Cancel => {
                        self.cursor = self.church.as_ref().map_or(0, |church| church.cursor);
                        self.screen = Screen::Church;
                        Effect::None
                    }
                    Button::Confirm => {
                        let Some(service) = service else {
                            return Effect::None;
                        };
                        let index = self.cursor;
                        match service {
                            Service::Divination => {
                                self.show_divination(index, party);
                            }
                            Service::Resurrection
                            | Service::Purification
                            | Service::Benediction => {
                                let member = &party.members[index];
                                let bits = self.statuses.get(index).copied().unwrap_or_default();
                                let needs = match service {
                                    Service::Resurrection => member.hp == 0,
                                    Service::Purification => bits.poisoned,
                                    Service::Benediction => bits.cursed,
                                    _ => false,
                                };
                                let line = if needs {
                                    church_line::TOO_POOR
                                } else {
                                    church::cure_line(service).map(|line| line + 2).unwrap_or(0)
                                };
                                let price = church::price(service, member).unwrap_or(0);
                                if !needs || price > party.gold {
                                    status(&format!(
                                        "church {service:?} on member {index}: refused (needs {needs}, price {price}, gold {}), HP {}",
                                        party.gold, member.hp
                                    ));
                                    let text = self
                                        .church
                                        .as_ref()
                                        .and_then(|church| church.messages.get(&line).cloned())
                                        .unwrap_or_default();
                                    let name = self.name(index);
                                    self.notice = Some(Notice {
                                        text,
                                        values: Vec::new(),
                                        target: Some(name),
                                        vocation: None,
                                        next: NoticeNext::Return,
                                        return_screen: Screen::Church,
                                    });
                                    self.screen = Screen::Notice;
                                    return Effect::None;
                                }
                                if let Some(church) = &mut self.church {
                                    church.member = index;
                                    church.cure = Some((service, index, price));
                                    church.confirm = 0;
                                }
                                self.cursor = 0;
                                self.screen = Screen::ChurchConfirm;
                            }
                            _ => {}
                        }
                        Effect::None
                    }
                }
            }
            Screen::ChurchConfirm => {
                let mut effect = Effect::None;
                match button {
                    Button::Up | Button::Down => {
                        if let Some(church) = &mut self.church {
                            church.confirm ^= 1;
                        }
                    }
                    Button::Cancel => {
                        self.cursor = 0;
                        self.screen = Screen::ChurchMembers;
                    }
                    Button::Confirm => {
                        let yes = self
                            .church
                            .as_ref()
                            .is_some_and(|church| church.confirm == 0);
                        let cure = self.church.as_ref().and_then(|church| church.cure);
                        self.screen = Screen::Church;
                        self.cursor = 0;
                        if yes && let Some((service, index, _)) = cure {
                            let rules = self.rules.as_ref();
                            let is_cursed = |item: u16| {
                                rules.is_some_and(|rules| {
                                    rules.get(&item).is_some_and(|rule| rule.cursed)
                                })
                            };
                            let applied = church::cure_with(
                                service,
                                party,
                                &mut self.statuses,
                                index,
                                is_cursed,
                            );
                            match applied {
                                Ok(cure) => {
                                    status(&format!(
                                        "church {service:?} on member {index}: {cure:?}, gold {}, HP {}",
                                        party.gold, party.members[index].hp
                                    ));
                                    let line =
                                        cure.prayer(service).or_else(|| cure.notice(service));
                                    if let Some(line) = line {
                                        self.show_line(
                                            line,
                                            Vec::new(),
                                            NoticeNext::Return,
                                            Screen::Church,
                                        );
                                        let name = self.name(index);
                                        if let Some(notice) = &mut self.notice {
                                            notice.target = Some(name);
                                        }
                                    }
                                    effect = Effect::None;
                                }
                                Err(ChurchError::NoStatus | ChurchError::NoMember) => {
                                    self.show_text("No such party member.");
                                }
                                Err(error) => {
                                    self.show_text(&format!("{error}."));
                                }
                            }
                        }
                    }
                }
                effect
            }
            Screen::Confession => self.confession_press(button),
        }
    }

    /// One key on the Confession: the question steps move the Yes/No cursor and take the
    /// answer, the others are pages (`ov_003::02159d0c`). The line's own `<PAGE>` wait comes
    /// first: a key on 1010's first page leaves for the second, where the question's window is
    /// drawn (`ds-greeting-2.png` → `ds-greeting-question.png`).
    fn confession_press(&mut self, button: Button) -> Effect {
        let Some(confession) = self.confession.clone() else {
            // The state went away with its church: nothing is left to show.
            self.close();
            return Effect::None;
        };
        if confession.page + 1 < confession.pages {
            // The message window's page wait takes any key (`Dialogue`'s `leaves_wait`:
            // `advance || confirm || cancel || up || down`), so the answer window sees no key
            // before the line's last page.
            if let Some(state) = &mut self.confession {
                state.page += 1;
            }
            return Effect::None;
        }
        if confession.step.asks() {
            match button {
                Button::Up | Button::Down => {
                    if let Some(state) = &mut self.confession {
                        state.choice ^= 1;
                    }
                    Effect::None
                }
                Button::Cancel => {
                    // X is the answer window's cancel (`func_ov003_0215bf18` returns -2), and
                    // every caller of `ov_003::02159d0c` folds -2 into "No" (`-2 || 1`): it is
                    // not a way back to the menu.
                    self.confession_answer(false)
                }
                Button::Confirm => self.confession_answer(confession.choice == 0),
            }
        } else if matches!(button, Button::Confirm | Button::Cancel) {
            self.confession_page(confession.step)
        } else {
            Effect::None
        }
    }

    /// The pages of a step's line ([`confession_pages`] over the `str_ch` words).
    fn confession_page_count(&self, step: ConfessionStep) -> usize {
        self.church
            .as_ref()
            .and_then(|church| church.messages.get(&step.line()))
            .map_or(1, |text| confession_pages(text))
    }

    /// The answer a question step takes: Yes is the first row (`func_ov003_0215a740` pays on
    /// `iVar5 == 0`). The row a window opens on is the `param_2` of `func_ov003_0215bf18`
    /// ([`ConfessionStep::first_row`]): the greeting and 1013 pass 0, the rest's two questions
    /// pass 1.
    fn confession_answer(&mut self, yes: bool) -> Effect {
        let Some(step) = self.confession.as_ref().map(|state| state.step) else {
            return Effect::None;
        };
        let next = match (step, yes) {
            // After a write, `0x59c` is set: substate 4's No goes straight to 1014 and state 9
            // instead of offering the rest (which would say the log was not recorded).
            (ConfessionStep::Continue, false) if self.confession_written_ok() => {
                ConfessionStep::Resting
            }
            (ConfessionStep::Greeting | ConfessionStep::Retry, true) => ConfessionStep::Saving,
            (ConfessionStep::Greeting | ConfessionStep::Retry, false) => ConfessionStep::Refused,
            (ConfessionStep::Continue, true) => ConfessionStep::Farewell,
            (ConfessionStep::Continue, false) => ConfessionStep::Rest,
            (ConfessionStep::Rest, true) => ConfessionStep::Resting,
            (ConfessionStep::Rest, false) => ConfessionStep::Retry,
            _ => step,
        };
        let pages = self.confession_page_count(next);
        if let Some(state) = &mut self.confession {
            state.step = next;
            state.choice = next.first_row();
            state.page = 0;
            state.pages = pages;
        }
        // `ov_003::02159d0c` substate 2: the greeting's Yes shows 100 ("Saving adventure
        // log") and fires the confession trigger while `Save_WriteStep` writes the slot.
        if next == ConfessionStep::Saving {
            Effect::Save
        } else {
            Effect::None
        }
    }

    /// Whether this visit wrote the log (`0x59c`).
    fn confession_written_ok(&self) -> bool {
        self.confession
            .as_ref()
            .is_some_and(|state| matches!(state.written, Some(Ok(()))))
    }

    /// A page's key: the next line, the end of the adventure, or the refusal's reason.
    fn confession_page(&mut self, step: ConfessionStep) -> Effect {
        let next = match step {
            ConfessionStep::Saving => match self
                .confession
                .as_ref()
                .and_then(|state| state.written.clone())
            {
                Some(Ok(())) => ConfessionStep::Recorded,
                Some(Err(reason)) => {
                    // The port has no container or could not write it: the reason replaces the
                    // line and the visit ends (the log was not recorded, so there is nothing
                    // for the priest to bless).
                    self.confession = None;
                    self.notice = Some(Notice {
                        text: reason.into_bytes(),
                        values: Vec::new(),
                        target: None,
                        vocation: None,
                        next: NoticeNext::Close,
                        return_screen: Screen::Church,
                    });
                    self.screen = Screen::Notice;
                    return Effect::None;
                }
                // The write reports in the same command (`Effect::Save`): stay on the line.
                None => step,
            },
            ConfessionStep::Recorded | ConfessionStep::Refused => ConfessionStep::Continue,
            ConfessionStep::Resting => ConfessionStep::PowerOff,
            ConfessionStep::PowerOff => {
                // 110 is the original's last line: state 9 shows it and stays there (`0x588`
                // never reaches 0xb), its words telling the player to switch the console off.
                // This build has no title screen to leave for, so the session ends here
                // (`App::end_session`).
                self.end_session = true;
                self.close();
                return Effect::None;
            }
            ConfessionStep::Farewell => {
                self.close();
                return Effect::None;
            }
            ConfessionStep::Greeting
            | ConfessionStep::Continue
            | ConfessionStep::Rest
            | ConfessionStep::Retry => step,
        };
        let pages = self.confession_page_count(next);
        if let Some(state) = &mut self.confession {
            state.step = next;
            state.page = 0;
            state.pages = pages;
        }
        Effect::None
    }

    /// Left/right on a screen: switches the shop between buying and selling, or takes back and
    /// adds a skill point.
    pub fn side(&mut self, right: bool) {
        if self.screen == Screen::Shop {
            self.shop_mode = if right { ShopMode::Sell } else { ShopMode::Buy };
            self.cursor = 0;
        }
        if self.screen == Screen::Bank {
            self.bank_side(right);
        }
        if self.screen == Screen::SkillUp {
            self.skillup_side(right);
        }
        if self.screen == Screen::Alchemy {
            self.alchemy_side(right);
        }
    }

    /// `H` on the item screen: pick a held slot for the bag item under the cursor.
    pub fn hold(&mut self, party: &Party) {
        if self.screen != Screen::Items {
            return;
        }
        let bag_rows = self.bag_rows(party);
        if self.cursor >= bag_rows {
            return;
        }
        if let Some(Source::Bag(item)) = self.item_source(party) {
            self.held_item = Some(item);
            self.cursor = 0;
            self.screen = Screen::HeldSlots;
        }
    }

    /// `T` on the item screen: take the held item under the cursor back to the bag.
    pub fn take(&mut self, party: &mut Party) {
        if self.screen != Screen::Items {
            return;
        }
        if let Some(Source::Held(slot)) = self.item_source(party)
            && held_to_bag(party, slot)
        {
            status(&format!("item: held slot {slot} -> bag"));
            let count = self.item_sources(party).len();
            self.cursor = self.cursor.min(count.saturating_sub(1));
        }
    }

    fn church_service(&self) -> Option<Service> {
        self.church
            .as_ref()
            .and_then(|church| church.selected)
            .filter(|service| {
                matches!(
                    service,
                    Service::Divination
                        | Service::Resurrection
                        | Service::Purification
                        | Service::Benediction
                )
            })
    }

    /// The live quest nibbles the Quest List screen reads (`App::service_button` sets this
    /// from the trigger state before each key; states do not change while the menu is open).
    pub(crate) fn set_quests(&mut self, quests: &BTreeMap<i32, u8>) {
        if self.quests != *quests {
            self.quests = quests.clone();
        }
    }

    /// The save's records and bestiary, snapshotted by the application before each key (the
    /// menu holds the field, so they do not change while a screen is open).
    pub(crate) fn set_records(
        &mut self,
        records: &dq9_core::records::Records,
        bestiary: &dq9_core::records::Bestiary,
    ) {
        if self.records != *records {
            self.records = *records;
        }
        if self.bestiary != *bestiary {
            self.bestiary = bestiary.clone();
        }
    }

    /// The save's Alchemy entries, snapshotted by the application before the screen opens
    /// (a craft updates the copy in `Services`; [`Services::take_progress`] hands it back).
    pub(crate) fn set_alchemy(&mut self, alchemy: &dq9_core::alchemy::Alchemy) {
        if self.alchemy != *alchemy {
            self.alchemy = alchemy.clone();
        }
    }

    /// The Alchemy entries and `Records` a craft changed since the last call, if any.
    pub(crate) fn take_progress(
        &mut self,
    ) -> Option<(dq9_core::alchemy::Alchemy, dq9_core::records::Records)> {
        if !self.progress_dirty {
            return None;
        }
        self.progress_dirty = false;
        Some((self.alchemy.clone(), self.records))
    }

    /// The quests the list shows: every quest whose nibble is not state 0, in the table's
    /// display order. Each row is `(label, enabled, footer)`, the selected row's description
    /// standing in the footer like the Misc. list's.
    pub(super) fn quest_rows(&self) -> Vec<(Vec<u8>, bool, Vec<u8>)> {
        self.quest_data
            .as_ref()
            .map(|data| data.rows(&self.quests))
            .unwrap_or_default()
    }

    /// One line of the Misc. file, empty when the ROM table has no such message.
    pub(crate) fn misc_message(&self, id: u16) -> Vec<u8> {
        self.misc
            .as_ref()
            .and_then(|messages| messages.get(&id))
            .cloned()
            .unwrap_or_default()
    }

    /// The Misc. screen's rows, in the original's order: the ROM's label, whether the entry
    /// has a handler in this build (Quick Save writes a slot, Allocate Skill Points opens
    /// `skillup`'s screen) and its description (4020 + code, the file having no 4026).
    pub(super) fn misc_rows(&self) -> Vec<(Vec<u8>, bool, Vec<u8>)> {
        (0..MISC_ROWS)
            .map(|code| {
                let code = code as u16;
                (
                    self.misc_message(misc_line::LABEL_BASE + code),
                    code as usize == misc_line::QUICK_SAVE_ROW
                        || code as usize == misc_line::ALLOCATE_ROW
                        || code as usize == misc_line::TACTICS_ROW
                        || code as usize == misc_line::QUEST_LIST_ROW,
                    self.misc_message(misc_line::DESCRIPTION_BASE + code),
                )
            })
            .collect()
    }

    /// The Quick Save wrote its slot: the original shows 4702 and returns to the title screen
    /// (`ov_002::02169efc`); this build has no title screen, so the menu closes and the field
    /// goes on.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn quick_save_done(&mut self) {
        let text = self.misc_message(misc_line::DONE);
        self.notice = Some(Notice {
            text,
            values: Vec::new(),
            target: None,
            vocation: None,
            next: NoticeNext::Close,
            return_screen: Screen::Misc,
        });
        self.screen = Screen::Notice;
    }

    /// The Quick Save could not write: the port's own words (the ROM's 4703 is the
    /// multiplayer refusal, which has no wireless session to apply to).
    pub(crate) fn quick_save_refused(&mut self, reason: &str) {
        self.show_text(reason);
    }

    fn show_text(&mut self, text: &str) {
        self.notice = Some(Notice {
            text: text.as_bytes().to_vec(),
            values: Vec::new(),
            target: None,
            vocation: None,
            next: NoticeNext::Return,
            return_screen: self.screen,
        });
        self.screen = Screen::Notice;
    }

    fn show_line(
        &mut self,
        line: u16,
        values: Vec<(u8, u32)>,
        next: NoticeNext,
        return_screen: Screen,
    ) {
        let text = self
            .inn
            .as_ref()
            .and_then(|inn| inn.messages.get(&line).cloned())
            .or_else(|| {
                self.church
                    .as_ref()
                    .and_then(|church| church.messages.get(&line).cloned())
            })
            .or_else(|| {
                self.equipment_messages
                    .as_ref()
                    .and_then(|messages| messages.get(&line).cloned())
            })
            .unwrap_or_default();
        self.notice = Some(Notice {
            text,
            values,
            target: None,
            vocation: None,
            next,
            return_screen,
        });
        self.screen = Screen::Notice;
    }

    fn show_divination(&mut self, index: usize, party: &Party) {
        let Some(data) = &self.data else {
            return;
        };
        let Some(member) = party.members.get(index) else {
            return;
        };
        let divination = church::divine(member, &data.levels);
        let values = match divination {
            church::Divination::Experience(wanted) => vec![(1, wanted)],
            _ => Vec::new(),
        };
        let Some(church) = &self.church else {
            return;
        };
        let text = church
            .messages
            .get(&divination.line())
            .cloned()
            .unwrap_or_default();
        let vocation = church
            .messages
            .get(&church::vocation_line(member.vocation))
            .cloned()
            .filter(|label| !label.is_empty());
        let name = self.name(index);
        self.notice = Some(Notice {
            text,
            values,
            target: Some(name),
            vocation,
            next: NoticeNext::Return,
            return_screen: Screen::Church,
        });
        self.screen = Screen::Notice;
    }

    /// The Confession's current line: its number and the `str_ch` file's own words.
    fn confession_line_text(&self) -> Option<(u16, &[u8])> {
        let confession = self.confession.as_ref()?;
        let line = confession.step.line();
        let text = self.church.as_ref()?.messages.get(&line)?;
        Some((line, text.as_slice()))
    }

    /// The Confession's current line number (tests; compiled wherever the tests are).
    #[cfg(test)]
    pub fn confession_line(&self) -> Option<u16> {
        self.confession_line_text().map(|(line, _)| line)
    }

    /// The notice's bytes as the window resolves them (tests).
    #[cfg(all(test, windows))]
    pub fn notice_text(&self) -> Option<Vec<u8>> {
        self.notice
            .as_ref()
            .map(|notice| self.resolved_notice_text(notice))
    }
}

/// The item's slot names, in the menu's order.
const SLOTS: [(EquipSlot, &[u8]); 8] = [
    (EquipSlot::Weapon, b"Weapon"),
    (EquipSlot::Shield, b"Shield"),
    (EquipSlot::Head, b"Head"),
    (EquipSlot::Torso, b"Torso"),
    (EquipSlot::Arms, b"Arms"),
    (EquipSlot::Legs, b"Legs"),
    (EquipSlot::Feet, b"Feet"),
    (EquipSlot::Accessory, b"Accessory"),
];

/// The port's field menu, in the order the window draws: its own five rows, then the
/// original's Misc. list. `Close` stays the fifth row (the equip screen leaves its slot index
/// as the cursor, so the rows the other screens return to keep their index).
const MENU: [(&[u8], Screen); 7] = [
    (b"Items", Screen::Items),
    (b"Equipment", Screen::Equip),
    (b"Attributes", Screen::Stats),
    (b"Spells", Screen::Spells),
    (b"Close", Screen::Closed),
    (b"Misc.", Screen::Misc),
    (b"Battle Records", Screen::Records),
];

/// The Misc. screen's entries, in the original's order: `ov_002::02166168` switches on the
/// chosen entry code, 0 to 8, and the labels are messages 4001..=4009 of
/// `data/bin/menu/str_tm.gp2` (4000 is the list's title). Code 7, **Quick Save**, has a write
/// handler in this build, code 2, **Allocate Skill Points**, opens the screen of [`skillup`] and
/// code 1, **Tactics**, the one of [`tactics`], and code 6, **Quest List**, the one of
/// `ov_004::02166198`; the others draw greyed.
const MISC_ROWS: usize = 9;

/// The Misc. file's message numbers (`data/bin/menu/str_tm.gp2`, `str_tm_en.nat`).
pub(crate) mod misc_line {
    /// The list's title: "Misc.".
    pub const TITLE: u16 = 4000;
    /// The first row's label; entry code `c` reads `LABEL_BASE + c`.
    pub const LABEL_BASE: u16 = 4001;
    /// The first row's description; entry code `c` reads `DESCRIPTION_BASE + c` (code 6 has
    /// no description: the file skips 4026).
    pub const DESCRIPTION_BASE: u16 = 4020;
    /// Entry code of Allocate Skill Points: 2, label 4003, description 4022.
    pub const ALLOCATE_ROW: usize = 2;
    /// Entry code of Tactics: 1, label 4002, description 4021.
    pub const TACTICS_ROW: usize = 1;
    /// Entry code of Quest List: 6, label 4007; the file skips its 4026 description.
    pub const QUEST_LIST_ROW: usize = 6;
    /// Entry code of Quick Save: 7, label 4008, description 4027.
    pub const QUICK_SAVE_ROW: usize = 7;
    /// The question the entry asks (`ov_002::02169efc`, sub-state 0).
    pub const ASK: u16 = 4700;
    /// Shown while the slot is written (sub-state 1); the window is the native application's.
    #[cfg(not(target_arch = "wasm32"))]
    pub const WRITING: u16 = 4701;
    /// Shown once it is written, before the title screen (sub-state 0x65); native only, like
    /// the write itself.
    #[cfg(not(target_arch = "wasm32"))]
    pub const DONE: u16 = 4702;
}

fn service_name(service: Service) -> &'static str {
    match service {
        Service::Confession => "Confession",
        Service::Divination => "Divination",
        Service::Resurrection => "Resurrection",
        Service::Purification => "Purification",
        Service::Benediction => "Benediction",
        Service::Nothing => "Nothing",
    }
}

/// Fills `<val_n>` with the numbers a facility line wants (`expand_values` would otherwise
/// use `n` itself).
fn substitute_values(text: &[u8], values: &[(u8, u32)]) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len());
    let mut index = 0;
    while index < text.len() {
        if text[index..].starts_with(b"<val_") {
            let rest = &text[index + 5..];
            if let Some(&digit) = rest.first()
                && digit.is_ascii_digit()
                && rest.get(1) == Some(&b'>')
                && let Some((_, value)) = values
                    .iter()
                    .find(|(slot, _)| *slot == digit.saturating_sub(b'0'))
            {
                out.extend_from_slice(value.to_string().as_bytes());
                index += 7;
                continue;
            }
        }
        out.push(text[index]);
        index += 1;
    }
    out
}

/// Replaces every `tag` byte sequence with `value`.
fn replace_tag(text: &mut Vec<u8>, tag: &[u8], value: &[u8]) {
    let mut out = Vec::with_capacity(text.len());
    let mut index = 0;
    while index < text.len() {
        if text[index..].starts_with(tag) {
            out.extend_from_slice(value);
            index += tag.len();
        } else {
            out.push(text[index]);
            index += 1;
        }
    }
    *text = out;
}

#[cfg(test)]
mod tests;
