//! The bank: what a deposit and a withdrawal move, and the amount window's digits.
//!
//! Source: the bank task of overlay 3. A talk line's `<BANK>` (tag code 3 of `func_0206f550`,
//! EU `0x0206f560`) makes `func_0206f6cc` (EU `0x0206f6dc`) call `ov_003::0217e300`, which starts
//! a task of kind `0x11` whose update (`ov_003::0217e3b8`) drives the screen object of
//! `ov_003::02168438`. Its state machine (`+0x4ec`): 0 loads `str_bank`, 1 the menu
//! (`ov_003::02168b50`), 2 the three labels (`ov_003::02168cc8`: Deposit, Withdrawal, Leave),
//! 3 a deposit and 4 a withdrawal (`ov_003::02168d3c`), 5 the farewell
//! (`ov_003::02169430`), 6 the end. `docs/re/facility.md`, § "The bank".
//!
//! **Everything moves in units of one thousand gold coins** — the greeting says so
//! (`str_bank` 1000), and the amount window has four digits followed by a printed `000`
//! (`ov_003::02169d10`). The two words are the party's: `+0xf6c` the purse and `+0xf68` the
//! account (`Save_UnpackMain`, `0x020a95b4`: `Main+0x2c30` → `+0xf6c`, `Main+0x2c34` →
//! `+0xf68`; slot offsets `11448` and `11452`), [`Party::gold`] and [`Party::gold_in_bank`].
//!
//! The limits are the literals of the code:
//!
//! | literal | value | used for |
//! |---|---:|---|
//! | `uRam0216941c` | 999,999,000 | the account's ceiling: a deposit that would pass it is refused; an account at it takes no deposit |
//! | `uRam02169420` | 9,999,000 | a purse at or above it takes no withdrawal |
//! | `uRam0216942c`, `uRam02169978` | 9,999,999 | the purse's ceiling ([`GOLD_MAX`]) |
//! | `iRam02169424` | 9,999 | the most units one amount window holds |

use crate::party::{GOLD_MAX, Party};

/// The unit a deposit and a withdrawal move: 1,000 gold coins (`str_bank` 1000).
pub const UNIT: u32 = 1_000;
/// The most an account holds after a deposit (`ov_003::02168d3c`, `uRam0216941c`).
pub const VAULT_MAX: u32 = 999_999_000;
/// A purse at or above this takes no withdrawal (`ov_003::02168d3c`, `uRam02169420`).
pub const PURSE_FULL: u32 = 9_999_000;
/// Digits of the amount window (`ov_003::02169d10` prints seven columns, four editable).
pub const AMOUNT_DIGITS: usize = 4;
/// The most units one amount holds (`iRam02169424`).
pub const AMOUNT_UNITS_MAX: u32 = 9_999;

/// The menu's services, in the order of its labels 0 and 1 (`ov_003::02168cc8`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Service {
    /// Gold on hand into the account (state 3, question 1010).
    Deposit,
    /// The account into gold on hand (state 4, question 1020).
    Withdraw,
}

impl Service {
    /// The label's number in `str_bank` and the menu's order.
    pub fn label(self) -> u16 {
        self as u16
    }
}

/// Why a deposit or a withdrawal was turned down, with the `str_bank` line the original says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// A deposit with less than one unit on hand (line 1013).
    PurseUnderUnit,
    /// A deposit with the account at its ceiling (line 1015).
    VaultFull,
    /// A deposit larger than the purse (line 1012); the window asks again.
    ShortOnHand,
    /// A deposit the account cannot take; `room` is what it still takes (line 1014,
    /// `<val_1>` = [`VAULT_MAX`] − account).
    VaultRoom { room: u32 },
    /// A withdrawal with nothing banked (line 1023).
    NothingBanked,
    /// A withdrawal with the purse at or above [`PURSE_FULL`], or one that would pass the
    /// purse's ceiling (line 1024).
    PurseFull,
    /// A withdrawal larger than the account (line 1022); the window asks again.
    OverBalance,
}

impl Refusal {
    /// The `str_bank` line (`bank_line`) the refusal is said with.
    pub fn line(self) -> u16 {
        use dq9_formats::facility::bank::bank_line::*;
        match self {
            Self::PurseUnderUnit => DEPOSIT_POOR,
            Self::VaultFull => VAULT_FULL,
            Self::ShortOnHand => DEPOSIT_SHORT,
            Self::VaultRoom { .. } => VAULT_ROOM,
            Self::NothingBanked => WITHDRAW_EMPTY,
            Self::PurseFull => CANNOT_CARRY,
            Self::OverBalance => WITHDRAW_OVER,
        }
    }

    /// Whether the original asks the amount again after the line (`ov_003::02168d3c` resets the
    /// digits and returns to state 1) rather than ending the visit with the farewell.
    pub fn asks_again(self) -> bool {
        matches!(self, Self::ShortOnHand | Self::OverBalance)
    }
}

/// What a deposit opens its amount window with: the most units it offers, or the refusal that
/// ends the visit (`ov_003::02168d3c`, state 0, deposit branch). The window opens at 0 and
/// offers 0 up to the purse in units; the account's room is checked when the amount is
/// confirmed ([`deposit`]).
pub fn deposit_limit(party: &Party) -> Result<u32, Refusal> {
    if party.gold_in_bank >= VAULT_MAX {
        return Err(Refusal::VaultFull);
    }
    if party.gold < UNIT {
        return Err(Refusal::PurseUnderUnit);
    }
    Ok((party.gold / UNIT).min(AMOUNT_UNITS_MAX))
}

/// What a withdrawal opens its amount window with (`ov_003::02168d3c`, state 0, withdrawal
/// branch): nothing banked and a full purse end the visit; otherwise the window offers up to
/// the smaller of the account in units and the units the purse still takes
/// (`9,999 − purse ÷ 1000`). An account under one unit therefore offers only 0.
pub fn withdraw_limit(party: &Party) -> Result<u32, Refusal> {
    if party.gold_in_bank == 0 {
        return Err(Refusal::NothingBanked);
    }
    if party.gold >= PURSE_FULL {
        return Err(Refusal::PurseFull);
    }
    let room = AMOUNT_UNITS_MAX.saturating_sub(party.gold / UNIT);
    Ok((party.gold_in_bank / UNIT).min(room))
}

/// Moves `gold` from the purse into the account (`ov_003::02168d3c`, state 2, the deposit
/// branch). The ceiling is tested first — `account + gold` above [`VAULT_MAX`] says how much
/// room is left — and then the purse (`ov_003::02169938` refuses when the purse is smaller than
/// the amount). `gold` is a multiple of [`UNIT`] when it comes from [`Amount::gold`].
///
/// # Errors
/// [`Refusal::VaultRoom`] or [`Refusal::ShortOnHand`]; the party is left as it was.
pub fn deposit(party: &mut Party, gold: u32) -> Result<(), Refusal> {
    if party.gold_in_bank.saturating_add(gold) > VAULT_MAX {
        return Err(Refusal::VaultRoom {
            room: VAULT_MAX.saturating_sub(party.gold_in_bank),
        });
    }
    if party.gold < gold {
        return Err(Refusal::ShortOnHand);
    }
    party.gold -= gold;
    party.gold_in_bank += gold;
    Ok(())
}

/// Moves `gold` from the account into the purse (`ov_003::02168d3c`, state 2, the withdrawal
/// branch): more than the account is refused, then a purse that would pass [`GOLD_MAX`].
///
/// # Errors
/// [`Refusal::OverBalance`] or [`Refusal::PurseFull`]; the party is left as it was.
pub fn withdraw(party: &mut Party, gold: u32) -> Result<(), Refusal> {
    if gold > party.gold_in_bank {
        return Err(Refusal::OverBalance);
    }
    if party.gold.saturating_add(gold) > GOLD_MAX {
        return Err(Refusal::PurseFull);
    }
    party.gold_in_bank -= gold;
    party.gold += gold;
    Ok(())
}

/// The amount window's four digits (`ov_003::02169eec`, `ov_003::021696f4`).
///
/// The window opens on 0000 with its cursor on the first column. Up and down turn the digit of
/// the column; left and right move the column, and **left on the first column sets the largest
/// amount** while **right on the last column clears it** (the key tests of `0x0216a45c` and
/// `0x0216a468`, which read the column before the move). An amount above the largest one the
/// window was opened with snaps back to it (`0x0216a5d0`). A digit turns within 0 to 9, except
/// that in a column after the first significant digit of the largest amount, and while every
/// digit before it equals that amount's, it turns only up to that amount's digit: so the window
/// cannot be turned past the largest amount digit by digit. Confirming an amount of 0 is a
/// cancel ([`Amount::gold`] is 0; `ov_003::02169eec` returns `-2`).
///
/// Whether left and right wrap round the columns is **not established** (the column cursor is
/// `func_0205d794`'s, a widget this model does not read); the window here stops at the ends.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Amount {
    digits: [u8; AMOUNT_DIGITS],
    max: [u8; AMOUNT_DIGITS],
    column: usize,
}

impl Amount {
    /// A window on 0000 whose largest amount is `max_units` units (at most
    /// [`AMOUNT_UNITS_MAX`]).
    pub fn new(max_units: u32) -> Self {
        Self {
            digits: [0; AMOUNT_DIGITS],
            max: digits_of(max_units.min(AMOUNT_UNITS_MAX)),
            column: 0,
        }
    }

    /// The units the digits read.
    pub fn units(&self) -> u32 {
        units_of(&self.digits)
    }

    /// The gold the amount stands for: the units times [`UNIT`].
    pub fn gold(&self) -> u32 {
        self.units() * UNIT
    }

    /// The largest amount, in units.
    pub fn max_units(&self) -> u32 {
        units_of(&self.max)
    }

    /// The digits, most significant first.
    pub fn digits(&self) -> [u8; AMOUNT_DIGITS] {
        self.digits
    }

    /// The column the cursor is on, 0 the most significant.
    pub fn column(&self) -> usize {
        self.column
    }

    /// How many values the digit of `column` turns through (`ov_003::021696f4`).
    pub fn range(&self, column: usize) -> u8 {
        let column = column.min(AMOUNT_DIGITS - 1);
        let first = self
            .max
            .iter()
            .position(|&d| d >= 1)
            .unwrap_or(AMOUNT_DIGITS - 1);
        let tied = (0..column).all(|i| self.max[i] <= self.digits[i]);
        if tied && column > first {
            self.max[column] + 1
        } else {
            10
        }
    }

    /// Up: the column's digit goes one higher, round to 0 after its last value.
    pub fn up(&mut self) {
        let range = self.range(self.column);
        let digit = &mut self.digits[self.column];
        *digit = (*digit + 1) % range;
        self.snap();
    }

    /// Down: the column's digit goes one lower, round to its last value after 0.
    pub fn down(&mut self) {
        let range = self.range(self.column);
        let digit = &mut self.digits[self.column];
        *digit = if *digit == 0 { range - 1 } else { *digit - 1 };
        self.snap();
    }

    /// Left: the column before; on the first column the largest amount.
    pub fn left(&mut self) {
        if self.column == 0 {
            self.digits = self.max;
        } else {
            self.column -= 1;
        }
    }

    /// Right: the column after; on the last column the amount is cleared.
    pub fn right(&mut self) {
        if self.column == AMOUNT_DIGITS - 1 {
            self.digits = [0; AMOUNT_DIGITS];
        } else {
            self.column += 1;
        }
    }

    fn snap(&mut self) {
        if self.units() > self.max_units() {
            self.digits = self.max;
        }
    }
}

fn digits_of(units: u32) -> [u8; AMOUNT_DIGITS] {
    let mut digits = [0; AMOUNT_DIGITS];
    let mut rest = units;
    for digit in digits.iter_mut().rev() {
        *digit = (rest % 10) as u8;
        rest /= 10;
    }
    digits
}

fn units_of(digits: &[u8; AMOUNT_DIGITS]) -> u32 {
    digits.iter().fold(0, |sum, &d| sum * 10 + u32::from(d))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn party(gold: u32, bank: u32) -> Party {
        let mut party = Party::new_game();
        party.gold = gold;
        party.gold_in_bank = bank;
        party
    }

    #[test]
    fn a_deposit_needs_a_unit_on_hand_and_room_in_the_vault() {
        assert_eq!(
            deposit_limit(&party(0, 0)),
            Err(Refusal::PurseUnderUnit),
            "an empty purse"
        );
        assert_eq!(deposit_limit(&party(999, 0)), Err(Refusal::PurseUnderUnit));
        assert_eq!(deposit_limit(&party(1_000, 0)), Ok(1));
        assert_eq!(deposit_limit(&party(1_999, 0)), Ok(1));
        assert_eq!(deposit_limit(&party(GOLD_MAX, 0)), Ok(9_999));
        assert_eq!(
            deposit_limit(&party(5_000, VAULT_MAX)),
            Err(Refusal::VaultFull),
            "the vault at its ceiling"
        );
        assert_eq!(
            deposit_limit(&party(5_000, VAULT_MAX - 1)),
            Ok(5),
            "one coin under the ceiling still opens the window"
        );
        // A full vault is told before a poor purse.
        assert_eq!(deposit_limit(&party(0, VAULT_MAX)), Err(Refusal::VaultFull));
    }

    #[test]
    fn a_withdrawal_needs_a_balance_and_room_in_the_purse() {
        assert_eq!(withdraw_limit(&party(0, 0)), Err(Refusal::NothingBanked));
        assert_eq!(
            withdraw_limit(&party(PURSE_FULL, 0)),
            Err(Refusal::NothingBanked),
            "nothing banked is told before a full purse"
        );
        assert_eq!(withdraw_limit(&party(0, 999)), Ok(0), "less than a unit");
        assert_eq!(withdraw_limit(&party(0, 1_000)), Ok(1));
        assert_eq!(withdraw_limit(&party(0, VAULT_MAX)), Ok(9_999));
        assert_eq!(withdraw_limit(&party(9_998_999, 50_000_000)), Ok(1));
        assert_eq!(
            withdraw_limit(&party(PURSE_FULL, 5_000)),
            Err(Refusal::PurseFull)
        );
        assert_eq!(
            withdraw_limit(&party(PURSE_FULL - 1, 5_000)),
            Ok(1),
            "the units the purse still takes"
        );
    }

    #[test]
    fn a_deposit_moves_whole_units_and_leaves_the_party_alone_when_refused() {
        let mut p = party(12_345, 7_000);
        deposit(&mut p, 5_000).unwrap();
        assert_eq!((p.gold, p.gold_in_bank), (7_345, 12_000));
        // Everything on hand in whole units, to the coin left over.
        deposit(&mut p, 7_000).unwrap();
        assert_eq!((p.gold, p.gold_in_bank), (345, 19_000));
        let before = p.clone();
        assert_eq!(deposit(&mut p, 1_000), Err(Refusal::ShortOnHand));
        assert_eq!(p, before);
    }

    #[test]
    fn a_deposit_is_held_to_the_vaults_ceiling() {
        let mut p = party(9_000_000, VAULT_MAX - 3_000);
        let before = p.clone();
        assert_eq!(
            deposit(&mut p, 4_000),
            Err(Refusal::VaultRoom { room: 3_000 })
        );
        assert_eq!(p, before);
        deposit(&mut p, 3_000).unwrap();
        assert_eq!(p.gold_in_bank, VAULT_MAX);
        assert_eq!(p.gold, 8_997_000);
        // At the ceiling a further unit is refused with no room left.
        assert_eq!(deposit(&mut p, 1_000), Err(Refusal::VaultRoom { room: 0 }));
    }

    #[test]
    fn the_ceiling_is_told_before_the_purse_is_checked() {
        // 4,000 over the room *and* more than the purse: the room line wins (`0x02168fdc`
        // tests the ceiling first).
        let mut p = party(1_000, VAULT_MAX - 3_000);
        assert_eq!(
            deposit(&mut p, 4_000),
            Err(Refusal::VaultRoom { room: 3_000 })
        );
    }

    #[test]
    fn a_withdrawal_pays_up_to_the_balance_and_the_purses_ceiling() {
        let mut p = party(500, 25_000);
        withdraw(&mut p, 10_000).unwrap();
        assert_eq!((p.gold, p.gold_in_bank), (10_500, 15_000));
        let before = p.clone();
        assert_eq!(withdraw(&mut p, 16_000), Err(Refusal::OverBalance));
        assert_eq!(p, before);
        withdraw(&mut p, 15_000).unwrap();
        assert_eq!((p.gold, p.gold_in_bank), (25_500, 0));

        let mut full = party(GOLD_MAX - 999, 5_000);
        let before = full.clone();
        assert_eq!(withdraw(&mut full, 1_000), Err(Refusal::PurseFull));
        assert_eq!(full, before);
        let mut room = party(GOLD_MAX - 1_000, 5_000);
        withdraw(&mut room, 1_000).unwrap();
        assert_eq!(room.gold, GOLD_MAX);
        assert_eq!(room.gold_in_bank, 4_000);
    }

    #[test]
    fn the_balance_is_told_before_the_purses_ceiling() {
        let mut p = party(GOLD_MAX, 1_000);
        assert_eq!(withdraw(&mut p, 2_000), Err(Refusal::OverBalance));
    }

    #[test]
    fn the_lines_and_the_again_rule_follow_the_screen() {
        use dq9_formats::facility::bank::bank_line::*;
        let cases = [
            (Refusal::PurseUnderUnit, DEPOSIT_POOR, false),
            (Refusal::VaultFull, VAULT_FULL, false),
            (Refusal::ShortOnHand, DEPOSIT_SHORT, true),
            (Refusal::VaultRoom { room: 1 }, VAULT_ROOM, false),
            (Refusal::NothingBanked, WITHDRAW_EMPTY, false),
            (Refusal::PurseFull, CANNOT_CARRY, false),
            (Refusal::OverBalance, WITHDRAW_OVER, true),
        ];
        for (refusal, line, again) in cases {
            assert_eq!(refusal.line(), line, "{refusal:?}");
            assert_eq!(refusal.asks_again(), again, "{refusal:?}");
        }
        assert_eq!(Service::Deposit.label(), DEPOSIT);
        assert_eq!(Service::Withdraw.label(), WITHDRAW);
    }

    #[test]
    fn the_window_opens_on_zero_and_reads_units() {
        let amount = Amount::new(1_234);
        assert_eq!(amount.digits(), [0, 0, 0, 0]);
        assert_eq!(amount.max_units(), 1_234);
        assert_eq!((amount.units(), amount.gold()), (0, 0));
        assert_eq!(Amount::new(50_000).max_units(), AMOUNT_UNITS_MAX);
    }

    #[test]
    fn left_on_the_first_column_takes_the_most_and_right_on_the_last_clears_it() {
        let mut amount = Amount::new(5_230);
        amount.left();
        assert_eq!(amount.units(), 5_230);
        assert_eq!(amount.column(), 0);
        for expected in 1..4 {
            amount.right();
            assert_eq!(amount.column(), expected);
        }
        assert_eq!(amount.units(), 5_230, "moving does not edit");
        amount.right();
        assert_eq!((amount.units(), amount.column()), (0, 3));
        amount.left();
        assert_eq!(amount.column(), 2);
    }

    #[test]
    fn a_digit_turns_through_ten_values_before_the_first_significant_column() {
        // Largest 0230: column 1 is the first significant one, so columns 0 and 1 turn through
        // 0-9 whatever the prefix; the snap keeps the amount in range.
        let mut amount = Amount::new(230);
        assert_eq!((amount.range(0), amount.range(1)), (10, 10));
        amount.up();
        assert_eq!(
            amount.units(),
            230,
            "1000 is above 230: snapped to the largest"
        );
    }

    #[test]
    fn a_column_after_the_first_significant_digit_stops_at_the_maximums_digit() {
        let mut amount = Amount::new(5_230);
        amount.up(); // column 0: 0 -> 1
        assert_eq!(amount.digits(), [1, 0, 0, 0]);
        // Digits before column 1 (1) are under 5: free to turn through 0-9.
        amount.right();
        assert_eq!(amount.range(1), 10);
        // Turn column 0 to 5: the prefix ties, so column 1 stops at 2.
        amount.left();
        for _ in 0..4 {
            amount.up();
        }
        assert_eq!(amount.digits(), [5, 0, 0, 0]);
        amount.right();
        assert_eq!(amount.range(1), 3);
        amount.down(); // 0 -> wraps to its last value, 2
        assert_eq!(amount.digits(), [5, 2, 0, 0]);
        amount.up(); // 2 -> 3 is out of its range: wraps to 0
        assert_eq!(amount.digits(), [5, 0, 0, 0]);
        // Column 2 under a tied prefix [5, 2] stops at 3.
        amount.down();
        amount.right();
        assert_eq!(amount.range(2), 4);
        amount.down();
        assert_eq!(amount.digits(), [5, 2, 3, 0]);
        amount.right();
        assert_eq!(
            amount.range(3),
            1,
            "[5, 2, 3] ties: the last column holds only 0"
        );
        amount.up();
        assert_eq!(amount.digits(), [5, 2, 3, 0]);
    }

    #[test]
    fn an_amount_past_the_maximum_snaps_back_to_it() {
        // Largest 0005: the first column turning to 1 would read 1005 units.
        let mut amount = Amount::new(5);
        amount.up();
        assert_eq!(amount.digits(), [0, 0, 0, 5]);
        assert_eq!(amount.units(), 5);
        // The last column turns freely up to the snap: 0 -> 5 is allowed, 5 -> 6 snaps to 5.
        amount.right();
        amount.right();
        amount.right();
        amount.right();
        assert_eq!(amount.units(), 0, "right on the last column cleared it");
        for _ in 0..5 {
            amount.up();
        }
        assert_eq!(amount.units(), 5);
        amount.up();
        assert_eq!(amount.units(), 5);
    }

    #[test]
    fn an_amount_of_zero_stands_for_no_gold() {
        let amount = Amount::new(0);
        assert_eq!(amount.gold(), 0);
        assert_eq!(amount.max_units(), 0);
    }
}
