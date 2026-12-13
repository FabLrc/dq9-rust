//! The bank: the screen a talk line's `<BANK>` opens (`docs/re/facility.md`, § "The bank").
//!
//! The rules are `dq9_core::facility::bank`; the words are `data/bin/menu/str_bank.gp2`
//! (`str_bank_en.nat`), read at the open. The flow follows the overlay's state machine
//! (`ov_003::02168438`): the greeting's pages (1000), the balance line with the
//! Deposit/Withdrawal/Leave menu (1001 or 1002, `ov_003::02168b50` and `02168cc8`), a deposit
//! or a withdrawal asking its amount in a four-digit window (1010, 1020; `02168d3c`,
//! `02169eec`), one line for the answer (1011 and 1021 paid, 1012/1022 asking again, 1014, 1013,
//! 1015, 1023, 1024 turning it down, 1030 for a cancel), and the farewell (1090 with nothing
//! banked, else 1091 with the balance; `0216abd8`). **A paid transfer ends the visit**: state 3
//! of `02168d3c` goes to the end (state 6) once the line is read, so one transfer is made a
//! visit, as in the original.
//!
//! **Not modelled**: the stylus (the digit arrows, the Confirm and Cancel buttons, labels 10
//! and 11), the original's layout (the window is the port's own, like every facility screen),
//! the DS's separate "gold on hand" window (the title carries both numbers) and the system
//! message 1009 it prints. Keys: Up and Down turn a digit (the menu's rows), Left and Right move
//! the column (Left on the first column takes the largest amount, Right on the last clears it),
//! Enter confirms, X cancels (the DS has A and X confirm, B cancel).

use std::collections::BTreeMap;

use anyhow::{Context as _, Result, ensure};
use dq9_core::facility::bank::{self, Amount, Refusal, Service, UNIT};
use dq9_core::party::Party;
use dq9_formats::Font;
use dq9_formats::battle::text::Language;
use dq9_formats::facility::bank::{ARCHIVE, Bank, bank_line};
use dq9_render::ui::{Atlas, Quad};

use super::draw::{atlas_text, glyph_lines};
use super::tables::{archive_member, copy_messages};
use super::{
    GREY, MARGIN, ROW, Screen, Services, VISIBLE_ROWS, WHITE, WINDOW, replace_tag,
    substitute_values,
};
use crate::app::status;
use crate::talk::Button;

/// The menu's rows: Deposit, Withdrawal, Leave (`str_bank` 0, 1, 2).
const MENU_ROWS: usize = 3;
/// The width of an amount column, in pixels.
const COLUMN: i32 = 14;

/// Where a run of lines leads once the last has been read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum After {
    /// The menu, with the balance line over it.
    Menu,
    /// The amount window again (`ov_003::02168d3c` returned to its state 1), with this
    /// largest amount.
    Amount(Service, u32),
    /// The visit ends.
    Close,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Step {
    /// Lines, a page at a time; a key reads the next.
    Pages {
        pages: Vec<Vec<u8>>,
        page: usize,
        after: After,
    },
    /// The balance line and the three rows.
    Menu { text: Vec<u8> },
    /// The question and the four digits.
    Amount {
        service: Service,
        amount: Amount,
        ask: Vec<u8>,
    },
}

/// The bank screen's state: the file's lines by number and where the visit is.
#[derive(Debug, Clone)]
pub(super) struct State {
    messages: BTreeMap<u16, Vec<u8>>,
    step: Step,
}

/// Splits a message at its `<PAGE>` marks, dropping the empty rest after the last one.
fn split_pages(text: &[u8]) -> Vec<Vec<u8>> {
    const PAGE: &[u8] = b"<PAGE>";
    let mut pages = Vec::new();
    let mut start = 0;
    let mut at = 0;
    while at < text.len() {
        if text[at..].starts_with(PAGE) {
            pages.push(text[start..at].to_vec());
            at += PAGE.len();
            start = at;
        } else {
            at += 1;
        }
    }
    pages.push(text[start..].to_vec());
    pages.retain(|page| !page.is_empty());
    pages
}

impl Services {
    /// Opens the bank (`<BANK>`): reads `str_bank` and starts the greeting.
    ///
    /// # Errors
    /// The file or its member is missing, malformed, or lacks a line the screen says.
    pub(super) fn open_bank(&mut self, rom: &[u8], party: &Party) -> Result<()> {
        let member = Bank::member(Language::English);
        let bytes = archive_member(rom, ARCHIVE, &member)?;
        let bank = Bank::parse(&bytes).with_context(|| format!("parsing {ARCHIVE}/{member}"))?;
        ensure!(
            bank.is_complete(),
            "{ARCHIVE}/{member} lacks a line the bank says"
        );
        let messages = copy_messages(bank.numbers(), |number| bank.message(number));
        self.bank = Some(State {
            messages,
            step: Step::Menu { text: Vec::new() },
        });
        self.screen = Screen::Bank;
        self.cursor = 0;
        // The greeting's pages, then the menu (`ov_003::02168b50`, state 0).
        self.bank_say(&[(bank_line::GREETING, None)], false, After::Menu, party);
        Ok(())
    }

    /// The lines of `str_bank` as pages: `<ADD>` dropped, `<LEADER>` and `<val_1>` filled.
    fn bank_pages(&self, line: u16, value: Option<u32>) -> Vec<Vec<u8>> {
        let Some(state) = &self.bank else {
            return Vec::new();
        };
        let mut text = state.messages.get(&line).cloned().unwrap_or_default();
        if let Some(value) = value {
            text = substitute_values(&text, &[(1, value)]);
        }
        replace_tag(&mut text, b"<ADD>", b"");
        replace_tag(&mut text, b"<LEADER>", &self.name(0));
        split_pages(&text)
    }

    /// Shows lines, then the farewell when `farewell` (the balance at this moment), then
    /// `after`.
    fn bank_say(
        &mut self,
        lines: &[(u16, Option<u32>)],
        farewell: bool,
        after: After,
        party: &Party,
    ) {
        let mut pages: Vec<Vec<u8>> = lines
            .iter()
            .flat_map(|&(line, value)| self.bank_pages(line, value))
            .collect();
        if farewell {
            // `ov_003::0216abd8`: 1090 with nothing banked, else 1091 with the balance.
            let balance = party.gold_in_bank;
            pages.extend(if balance == 0 {
                self.bank_pages(bank_line::FAREWELL_EMPTY, None)
            } else {
                self.bank_pages(bank_line::FAREWELL, Some(balance))
            });
        }
        if let Some(state) = &mut self.bank {
            state.step = Step::Pages {
                pages,
                page: 0,
                after,
            };
        }
    }

    /// Where a finished run of lines leads.
    fn bank_after(&mut self, after: After, party: &Party) {
        match after {
            After::Close => self.close(),
            After::Menu => {
                // The balance line the menu stands under (`ov_003::02168b50`, state 0).
                let text = if party.gold_in_bank == 0 {
                    self.bank_pages(bank_line::BALANCE_NONE, None)
                } else {
                    self.bank_pages(bank_line::BALANCE, Some(party.gold_in_bank))
                }
                .concat();
                self.cursor = 0;
                if let Some(state) = &mut self.bank {
                    state.step = Step::Menu { text };
                }
            }
            After::Amount(service, max) => self.bank_ask(service, max, party),
        }
    }

    /// The amount window of `service` on 0000 with `max` units its largest.
    fn bank_ask(&mut self, service: Service, max: u32, party: &Party) {
        let ask = match service {
            Service::Deposit => self.bank_pages(bank_line::DEPOSIT_ASK, None),
            Service::Withdraw => self.bank_pages(bank_line::WITHDRAW_ASK, Some(party.gold_in_bank)),
        }
        .concat();
        if let Some(state) = &mut self.bank {
            state.step = Step::Amount {
                service,
                amount: Amount::new(max),
                ask,
            };
        }
    }

    /// A command key on the bank screen.
    pub(super) fn press_bank(&mut self, button: Button, party: &mut Party) {
        let Some(step) = self.bank.as_ref().map(|state| state.step.clone()) else {
            self.close();
            return;
        };
        match step {
            Step::Pages { pages, page, after } => {
                if !matches!(button, Button::Confirm | Button::Cancel) {
                    return;
                }
                if page + 1 < pages.len() {
                    if let Some(State {
                        step: Step::Pages { page: shown, .. },
                        ..
                    }) = &mut self.bank
                    {
                        *shown = page + 1;
                    }
                } else {
                    self.bank_after(after, party);
                }
            }
            Step::Menu { .. } => match button {
                Button::Up => self.cursor = (self.cursor + MENU_ROWS - 1) % MENU_ROWS,
                Button::Down => self.cursor = (self.cursor + 1) % MENU_ROWS,
                Button::Confirm => match self.cursor {
                    0 => self.bank_enter(Service::Deposit, party),
                    1 => self.bank_enter(Service::Withdraw, party),
                    _ => self.bank_say(&[], true, After::Close, party),
                },
                // B on the menu is the Leave row (`ov_003::02168cc8`: -2 folds into choice 2).
                Button::Cancel => self.bank_say(&[], true, After::Close, party),
            },
            Step::Amount {
                service,
                mut amount,
                ask,
            } => match button {
                Button::Up | Button::Down => {
                    if matches!(button, Button::Up) {
                        amount.up();
                    } else {
                        amount.down();
                    }
                    self.bank_set_amount(service, amount, ask);
                }
                Button::Cancel => self.bank_changed_mind(party),
                Button::Confirm => self.bank_confirm(service, &amount, party),
            },
        }
    }

    fn bank_set_amount(&mut self, service: Service, amount: Amount, ask: Vec<u8>) {
        if let Some(state) = &mut self.bank {
            state.step = Step::Amount {
                service,
                amount,
                ask,
            };
        }
    }

    /// Left and right on the amount window: the column.
    pub(super) fn bank_side(&mut self, right: bool) {
        let Some(State {
            step: Step::Amount { amount, .. },
            ..
        }) = &mut self.bank
        else {
            return;
        };
        if right {
            amount.right();
        } else {
            amount.left();
        }
    }

    /// The menu's Deposit or Withdrawal: the amount window, or the line that turns it down
    /// and the farewell (`ov_003::02168d3c`, state 0).
    fn bank_enter(&mut self, service: Service, party: &Party) {
        let limit = match service {
            Service::Deposit => bank::deposit_limit(party),
            Service::Withdraw => bank::withdraw_limit(party),
        };
        match limit {
            Ok(max) => self.bank_ask(service, max, party),
            Err(refusal) => {
                status(&format!(
                    "bank: {service:?} refused at the door ({refusal:?}), purse {}, account {}",
                    party.gold, party.gold_in_bank
                ));
                self.bank_refuse(refusal, party);
            }
        }
    }

    /// The amount window's Cancel, or an amount of 0 (`ov_003::02169eec` returns `-2`): 1030,
    /// then the farewell.
    fn bank_changed_mind(&mut self, party: &Party) {
        self.bank_say(
            &[(bank_line::CHANGED_MIND, None)],
            true,
            After::Close,
            party,
        );
    }

    /// The line of a refusal: the farewell follows, except for the two that ask the amount
    /// again (those are handled where the amount is confirmed).
    fn bank_refuse(&mut self, refusal: Refusal, party: &Party) {
        let value = match refusal {
            Refusal::VaultRoom { room } => Some(room),
            _ => None,
        };
        self.bank_say(&[(refusal.line(), value)], true, After::Close, party);
    }

    /// The amount window's Confirm: the rule, then the line it earns.
    fn bank_confirm(&mut self, service: Service, amount: &Amount, party: &mut Party) {
        let gold = amount.gold();
        if gold == 0 {
            self.bank_changed_mind(party);
            return;
        }
        let result = match service {
            Service::Deposit => bank::deposit(party, gold),
            Service::Withdraw => bank::withdraw(party, gold),
        };
        status(&format!(
            "bank: {service:?} {gold} -> {result:?}, purse {}, account {}",
            party.gold, party.gold_in_bank
        ));
        match result {
            Ok(()) => {
                let line = match service {
                    Service::Deposit => bank_line::DEPOSITED,
                    Service::Withdraw => bank_line::WITHDREW,
                };
                self.bank_say(&[(line, Some(gold))], true, After::Close, party);
            }
            Err(refusal) if refusal.asks_again() => {
                // The line, then the same window on 0000 (`ov_003::02168d3c`: the digits and
                // the amount are reset and state 1 opens it again with the same largest amount).
                self.bank_say(
                    &[(refusal.line(), None)],
                    false,
                    After::Amount(service, amount.max_units()),
                    party,
                );
            }
            Err(refusal) => self.bank_refuse(refusal, party),
        }
    }

    /// The bank's title: the purse and the account, the numbers the DS prints in its own
    /// windows.
    fn bank_title(party: &Party) -> Vec<u8> {
        format!(
            "Bank   on hand {}   banked {}",
            party.gold, party.gold_in_bank
        )
        .into_bytes()
    }

    /// The quads of the bank screen.
    pub(super) fn bank_quads(&self, atlas: &Atlas, font: &Font<'_>, party: &Party) -> Vec<Quad> {
        let mut out = Vec::new();
        atlas.window(WINDOW, crate::talk::FILL, &mut out);
        atlas_text(
            atlas,
            font,
            &Self::bank_title(party),
            WINDOW[0] + MARGIN[0],
            WINDOW[1] + MARGIN[1],
            WHITE,
            &mut out,
        );
        let Some(state) = &self.bank else {
            return out;
        };
        let width = WINDOW[2] - 2 * MARGIN[0];
        let top = WINDOW[1] + MARGIN[1] + 20;
        let bottom = WINDOW[1] + WINDOW[3] - MARGIN[1] - 8;
        let lines = |out: &mut Vec<Quad>, text: &[u8], rows: usize| {
            for (index, line) in glyph_lines(font, text, width).iter().take(rows).enumerate() {
                atlas.text(
                    line,
                    WINDOW[0] + MARGIN[0],
                    top + index as i32 * ROW,
                    WHITE,
                    out,
                );
            }
        };
        let footer: &[u8] = match &state.step {
            Step::Pages { pages, page, .. } => {
                lines(
                    &mut out,
                    pages.get(*page).map_or(&[][..], Vec::as_slice),
                    VISIBLE_ROWS,
                );
                b"Enter: continue"
            }
            Step::Menu { text } => {
                lines(&mut out, text, VISIBLE_ROWS - MENU_ROWS);
                let base = bottom - MENU_ROWS as i32 * ROW;
                for row in 0..MENU_ROWS {
                    let label = state
                        .messages
                        .get(&(row as u16))
                        .map_or(&[][..], Vec::as_slice);
                    let y = base + row as i32 * ROW;
                    if row == self.cursor {
                        atlas_text(atlas, font, b">", WINDOW[0] + MARGIN[0], y, WHITE, &mut out);
                    }
                    atlas_text(
                        atlas,
                        font,
                        label,
                        WINDOW[0] + MARGIN[0] + 12,
                        y,
                        WHITE,
                        &mut out,
                    );
                }
                b"Enter: choose   X: leave"
            }
            Step::Amount { amount, ask, .. } => {
                lines(&mut out, ask, VISIBLE_ROWS - 2);
                let y = bottom - 2 * ROW;
                let x0 = WINDOW[0] + MARGIN[0] + 12;
                for (column, digit) in amount.digits().iter().enumerate() {
                    let x = x0 + column as i32 * COLUMN;
                    if column == amount.column() {
                        out.push(
                            atlas.solid([x - 2, y - 2, COLUMN - 2, ROW - 2], crate::talk::SELECTED),
                        );
                    }
                    atlas_text(
                        atlas,
                        font,
                        digit.to_string().as_bytes(),
                        x,
                        y,
                        WHITE,
                        &mut out,
                    );
                }
                atlas_text(
                    atlas,
                    font,
                    b",000 gold",
                    x0 + bank::AMOUNT_DIGITS as i32 * COLUMN,
                    y,
                    WHITE,
                    &mut out,
                );
                atlas_text(
                    atlas,
                    font,
                    format!("up to {}", amount.max_units() * UNIT).as_bytes(),
                    x0,
                    y + ROW,
                    GREY,
                    &mut out,
                );
                b"Up/Down: digit  Left/Right: column  Enter: confirm  X: cancel"
            }
        };
        atlas_text(
            atlas,
            font,
            footer,
            WINDOW[0] + MARGIN[0],
            bottom,
            GREY,
            &mut out,
        );
        out
    }

    /// The step the bank is on, for the tests.
    #[cfg(test)]
    fn bank_step(&self) -> Option<&Step> {
        self.bank.as_ref().map(|state| &state.step)
    }

    /// The text of the page the bank shows, for the tests.
    #[cfg(test)]
    fn bank_text(&self) -> Vec<u8> {
        match self.bank_step() {
            Some(Step::Pages { pages, page, .. }) => pages.get(*page).cloned().unwrap_or_default(),
            Some(Step::Menu { text }) => text.clone(),
            Some(Step::Amount { ask, .. }) => ask.clone(),
            None => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests;
