//! The bank's words: the system-string file `str_bank` of `data/bin/menu/str_bank.gp2`.
//!
//! A talk line that holds `<BANK>` starts the bank task (`docs/re/facility.md`, § "The bank");
//! its screen, overlay 3's `ov_003::02168438` state machine, loads
//! `data/bin/menu/str_bank.gp2` and its `str_bank_<LG>.nat` member (the two literals at
//! `0x02168b34` and `0x02168b38`). The member is in the system-strings layout that
//! [`MessageTable`] reads. Unlike an inn or a church there is only one file, so the tag carries
//! no number.

use crate::battle::text::{Language, MessageTable};
use nds_rom::Result;

/// The archive the bank task loads (`ov_003::02168b34`).
pub const ARCHIVE: &str = "data/bin/menu/str_bank.gp2";

/// Message numbers of the bank's file, as `ov_003::02168b50` (the menu), `ov_003::02168d3c`
/// (a deposit or a withdrawal) and `ov_003::0216abd8` (the farewell) read them.
pub mod bank_line {
    /// Menu label: Deposit (the first row; the choice 0 of `ov_003::02168cc8`).
    pub const DEPOSIT: u16 = 0;
    /// Menu label: Withdrawal (choice 1).
    pub const WITHDRAW: u16 = 1;
    /// Menu label: Leave (choice 2).
    pub const LEAVE: u16 = 2;
    /// The amount window's Confirm button.
    pub const CONFIRM: u16 = 10;
    /// The amount window's Cancel button.
    pub const CANCEL: u16 = 11;
    /// The greeting: the vault, the units of one thousand and the fees (several pages).
    pub const GREETING: u16 = 1000;
    /// Said after the greeting when nothing is banked; ends in `<ADD>`, the menu follows.
    pub const BALANCE_NONE: u16 = 1001;
    /// Said after the greeting when the vault holds something (`<val_1>` the balance).
    pub const BALANCE: u16 = 1002;
    /// A deposit's question; `<ADD>`, the amount window follows.
    pub const DEPOSIT_ASK: u16 = 1010;
    /// A deposit was taken (`<val_1>` the amount).
    pub const DEPOSITED: u16 = 1011;
    /// "You do not have that much on you": the deposit asked for more than the purse holds.
    pub const DEPOSIT_SHORT: u16 = 1012;
    /// The purse holds less than one unit (1000): no deposit is possible.
    pub const DEPOSIT_POOR: u16 = 1013;
    /// The vault cannot take the amount (`<val_1>` the room left).
    pub const VAULT_ROOM: u16 = 1014;
    /// The vault is full: no deposit is possible.
    pub const VAULT_FULL: u16 = 1015;
    /// A withdrawal's question (`<val_1>` the balance); `<ADD>`.
    pub const WITHDRAW_ASK: u16 = 1020;
    /// A withdrawal was paid (`<val_1>` the amount).
    pub const WITHDREW: u16 = 1021;
    /// The withdrawal asked for more than the balance.
    pub const WITHDRAW_OVER: u16 = 1022;
    /// Nothing is banked: no withdrawal is possible.
    pub const WITHDRAW_EMPTY: u16 = 1023;
    /// The purse could not hold the amount (it would pass the cap, or is already at it).
    pub const CANNOT_CARRY: u16 = 1024;
    /// The amount window was cancelled, or the amount was 0 (`-2` of `ov_003::02169eec`).
    pub const CHANGED_MIND: u16 = 1030;
    /// The farewell when nothing is banked (`ov_003::0216abd8`, `uRam0216acec`).
    pub const FAREWELL_EMPTY: u16 = 1090;
    /// The farewell with the balance (`<val_1>`, `uRam0216ace8`).
    pub const FAREWELL: u16 = 1091;
}

/// The bank's file (`str_bank`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bank<'a> {
    messages: MessageTable<'a>,
}

impl<'a> Bank<'a> {
    /// Parses `str_bank_<language>.nat`.
    ///
    /// # Errors
    /// [`nds_rom::Error`] on a malformed `.nat` head, record or string.
    pub fn parse(data: &'a [u8]) -> Result<Self> {
        Ok(Self {
            messages: MessageTable::parse(data)?,
        })
    }

    /// The member of [`ARCHIVE`], `str_bank_<language>.nat`.
    pub fn member(language: Language) -> String {
        format!("str_bank_{}.nat", language.suffix())
    }

    /// The text of message `number`, markup included.
    pub fn message(&self, number: u16) -> Option<&'a [u8]> {
        self.messages.message(number)
    }

    /// The message numbers of the file, in file order.
    pub fn numbers(&self) -> impl Iterator<Item = u16> + '_ {
        self.messages.numbers()
    }

    /// Whether the file holds every line the screen needs: the three labels and the lines of
    /// the greeting, the two questions, the notices and the farewells.
    pub fn is_complete(&self) -> bool {
        use bank_line::*;
        [
            DEPOSIT,
            WITHDRAW,
            LEAVE,
            GREETING,
            BALANCE_NONE,
            BALANCE,
            DEPOSIT_ASK,
            DEPOSITED,
            DEPOSIT_SHORT,
            DEPOSIT_POOR,
            VAULT_ROOM,
            VAULT_FULL,
            WITHDRAW_ASK,
            WITHDREW,
            WITHDRAW_OVER,
            WITHDRAW_EMPTY,
            CANNOT_CARRY,
            CHANGED_MIND,
            FAREWELL_EMPTY,
            FAREWELL,
        ]
        .into_iter()
        .all(|number| self.message(number).is_some())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A `.nat` member in the system-strings layout: a head word, 8-byte records, the strings.
    fn nat(messages: &[(u16, &str)]) -> Vec<u8> {
        let (mut strings, mut records) = (Vec::new(), Vec::new());
        for (number, text) in messages {
            records.extend(u32::from(*number).to_le_bytes());
            records.extend((strings.len() as u32).to_le_bytes());
            strings.extend(text.as_bytes());
            strings.push(0);
        }
        let head = messages.len() as u32 | ((strings.len() as u32) << 12);
        let mut out = head.to_le_bytes().to_vec();
        out.extend(records);
        out.extend(strings);
        out
    }

    #[test]
    fn the_member_follows_the_language_suffix() {
        assert_eq!(Bank::member(Language::English), "str_bank_en.nat");
        assert_eq!(Bank::member(Language::French), "str_bank_fr.nat");
    }

    #[test]
    fn a_file_missing_a_line_is_incomplete() {
        let all: Vec<(u16, &str)> = [0u16, 1, 2, 1000, 1001, 1002]
            .into_iter()
            .chain([
                1010, 1011, 1012, 1013, 1014, 1015, 1020, 1021, 1022, 1023, 1024,
            ])
            .chain([1030, 1090, 1091])
            .map(|number| (number, "x"))
            .collect();
        let bytes = nat(&all);
        assert!(Bank::parse(&bytes).unwrap().is_complete());
        let fewer: Vec<_> = all.iter().copied().filter(|(n, _)| *n != 1024).collect();
        let bytes = nat(&fewer);
        let bank = Bank::parse(&bytes).unwrap();
        assert!(!bank.is_complete());
        assert_eq!(bank.message(1090), Some(b"x".as_slice()));
        assert_eq!(bank.message(1024), None);
    }
}
