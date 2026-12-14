//! Quests: the four states of `Quest_State` (`0x0206e130`), the accepted-quest log
//! (`QuestLog_Accept` `0x020961c0`, `QuestLog_Remove` `0x0209645c`) and the transitions the
//! trigger actions and the quest list drive. Tables, save layout and evidence in
//! `docs/re/quests.md`.
//!
//! port: 0x0206e130, 0x0206e174, 0x0206e110, 0x0206e228, 0x020961c0, 0x0209646c
//!
//! The state is the low two bits of the quest's save nibble (`+0x2cc`, one quartet per
//! quest); bits 2 and 3 are flags the transitions keep. A quest is offered by the scripts
//! (state 1), accepted from the log (2) and completed by `Quest_Complete` (3); a cancel
//! returns it to 1 (`func_0206e218`). The log holds at most eight accepted quests, sorted by
//! quest id; completion and cancellation remove the entry.

use core::fmt;
use std::collections::BTreeMap;

use dq9_formats::save::QuestLogEntry;

/// Accepted quests the log can hold (`QuestLog_Accept` tests `< 8`).
pub const LOG_CAPACITY: usize = 8;
/// Quests the save has a nibble for (`Quest_State` accepts `0..=0xcb`).
pub const QUEST_COUNT: usize = 0xcc;
/// Word bit `QuestLog_Accept` sets on an entry it adds (`local_24 | 0x800`).
pub const ACCEPTED_BIT: u32 = 0x800;

/// The four states of a quest (`Quest_State`'s two bits). Names follow the texts and the
/// dialogue conditions (`docs/re/dialogue.md`, § "Quest").
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum QuestState {
    /// Not yet available (condition `-1`).
    Unavailable,
    /// Available: the offer is on (`misc` condition 3, state 1).
    Available,
    /// Accepted: on the adventure log (condition 0, state 2).
    Accepted,
    /// Completed (condition 2, state 3).
    Completed,
}

impl QuestState {
    /// The state the low two bits of a nibble name; bits 2 and 3 are ignored.
    pub const fn from_nibble(nibble: u8) -> Self {
        match nibble & 3 {
            0 => Self::Unavailable,
            1 => Self::Available,
            2 => Self::Accepted,
            _ => Self::Completed,
        }
    }

    /// The two bits to store in a nibble (`Quest_SetState`).
    pub const fn bits(self) -> u8 {
        self as u8
    }

    /// A label for the port's list (the ROM's quest file has no state names; the screen's
    /// own labels are dates only, `str_que` 0 and 2).
    pub const fn label(self) -> &'static str {
        match self {
            Self::Unavailable => "Not available",
            Self::Available => "Available",
            Self::Accepted => "Accepted",
            Self::Completed => "Completed",
        }
    }
}

/// A quest transition the rules refuse.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuestError {
    /// The quest id is not below [`QUEST_COUNT`].
    OutOfRange(u16),
    /// `accept` needs an available quest (state 1).
    NotAvailable(u16, QuestState),
    /// `complete` and `cancel` need an accepted quest (state 2).
    NotAccepted(u16, QuestState),
    /// The log already holds the quest (`QuestLog_Accept` refuses a duplicate).
    AlreadyLogged(u16),
    /// Eight quests are already accepted (`QuestLog_Accept` refuses the ninth).
    LogFull(u16),
}

impl fmt::Display for QuestError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::OutOfRange(quest) => write!(f, "quest {quest} is out of range"),
            Self::NotAvailable(quest, state) => {
                write!(
                    f,
                    "quest {quest} is {} and cannot be accepted",
                    state.label()
                )
            }
            Self::NotAccepted(quest, state) => {
                write!(
                    f,
                    "quest {quest} is {} and cannot be finished",
                    state.label()
                )
            }
            Self::AlreadyLogged(quest) => write!(f, "quest {quest} is already on the log"),
            Self::LogFull(quest) => write!(f, "quest {quest} cannot be accepted: the log is full"),
        }
    }
}

impl std::error::Error for QuestError {}

fn check(quest: u16) -> Result<usize, QuestError> {
    let index = usize::from(quest);
    if index >= QUEST_COUNT {
        return Err(QuestError::OutOfRange(quest));
    }
    Ok(index)
}

/// State of `quest`: the low two bits of its nibble, `Unavailable` outside the array.
pub fn state(states: &BTreeMap<i32, u8>, quest: u16) -> QuestState {
    if usize::from(quest) >= QUEST_COUNT {
        return QuestState::Unavailable;
    }
    QuestState::from_nibble(states.get(&i32::from(quest)).copied().unwrap_or(0))
}

/// Nibble with its low two bits replaced, bits 2 and 3 kept (`Quest_SetState` `0x0206e164`).
pub fn with_state(nibble: u8, state: QuestState) -> u8 {
    (nibble & !3) | state.bits()
}

/// Writes `state` into the quest's nibble, keeping the two flag bits. Returns the previous
/// state (the original's `Quest_SetState` has no return value; the caller tests it before).
pub fn set_state(states: &mut BTreeMap<i32, u8>, quest: u16, state: QuestState) -> QuestState {
    let previous = self::state(states, quest);
    let nibble = states.get(&i32::from(quest)).copied().unwrap_or(0);
    states.insert(i32::from(quest), with_state(nibble, state));
    previous
}

/// The offer transition (`func_0206e218`): an unavailable quest becomes available and bit 2
/// of its nibble is set. Returns whether the state changed.
pub fn offer(states: &mut BTreeMap<i32, u8>, quest: u16) -> Result<bool, QuestError> {
    let index = check(quest)?;
    let nibble = states.get(&i32::from(quest)).copied().unwrap_or(0);
    if QuestState::from_nibble(nibble) != QuestState::Unavailable {
        return Ok(false);
    }
    // func_0206e218 sets bit 2 (0x4 low quartet, 0x40 high quartet) and then state 1.
    let flag = if index % 2 == 0 { 0x4 } else { 0x40 };
    states.insert(
        i32::from(quest),
        with_state(nibble | flag, QuestState::Available),
    );
    Ok(true)
}

/// Adds an accepted entry to the log (`QuestLog_Accept`, `0x020961c0`): the log must have
/// room, the quest must be available and not already listed; the state becomes 2.
///
/// The original copies the offer record's word (bits 9-13 carry the offer's flags); without
/// the offer record the entry carries [`ACCEPTED_BIT`] only, and the log's six value
/// halfwords stay zero until the scripts (`condition 0x4e`'s `<val_n>`) write them.
pub fn accept(
    states: &mut BTreeMap<i32, u8>,
    log: &mut Vec<QuestLogEntry>,
    quest: u16,
) -> Result<QuestLogEntry, QuestError> {
    check(quest)?;
    let current = self::state(states, quest);
    if current != QuestState::Available {
        return Err(QuestError::NotAvailable(quest, current));
    }
    if log.iter().any(|entry| (entry.word & 0x1ff) as u16 == quest) {
        return Err(QuestError::AlreadyLogged(quest));
    }
    if log.len() >= LOG_CAPACITY {
        return Err(QuestError::LogFull(quest));
    }
    let entry = QuestLogEntry {
        word: u32::from(quest) | ACCEPTED_BIT,
        values: [0; 6],
    };
    log.push(entry);
    log.sort_by_key(|entry| entry.word & 0x1ff);
    set_state(states, quest, QuestState::Accepted);
    Ok(entry)
}

/// Completes an accepted quest (`Quest_Complete` + `QuestLog_Remove`, `func_02095cfc`): the
/// entry is removed and the state becomes 3. Returns the removed entry, whose six values
/// hold the progress the list last showed.
pub fn complete(
    states: &mut BTreeMap<i32, u8>,
    log: &mut Vec<QuestLogEntry>,
    quest: u16,
) -> Result<Option<QuestLogEntry>, QuestError> {
    check(quest)?;
    let current = self::state(states, quest);
    if current != QuestState::Accepted {
        return Err(QuestError::NotAccepted(quest, current));
    }
    let removed = log
        .iter()
        .position(|entry| (entry.word & 0x1ff) as u16 == quest)
        .map(|index| log.remove(index));
    set_state(states, quest, QuestState::Completed);
    Ok(removed)
}

/// Cancels an accepted quest (`func_02095d30` with `param_3`): the entry is removed and the
/// state returns to available (`func_0206e218`), the original's own "offer again" path.
pub fn cancel(
    states: &mut BTreeMap<i32, u8>,
    log: &mut Vec<QuestLogEntry>,
    quest: u16,
) -> Result<Option<QuestLogEntry>, QuestError> {
    check(quest)?;
    let current = self::state(states, quest);
    if current != QuestState::Accepted {
        return Err(QuestError::NotAccepted(quest, current));
    }
    let removed = log
        .iter()
        .position(|entry| (entry.word & 0x1ff) as u16 == quest)
        .map(|index| log.remove(index));
    set_state(states, quest, QuestState::Available);
    Ok(removed)
}

/// Whether the offer table's quest may be shown now: its prerequisite is absent or completed
/// and the track's chapter/step reach the offer's requirement (`0x02094fe4`'s
/// `Quest_State` test and `0x02095b30`'s progress comparison).
pub fn offerable(
    states: &BTreeMap<i32, u8>,
    offer: &dq9_formats::quest::QuestOffer,
    chapter: u8,
    step: u8,
) -> bool {
    let (need_chapter, need_step) = offer.progress();
    let progress = u16::from(chapter) * 100 + u16::from(step);
    let need = u16::from(need_chapter) * 100 + u16::from(need_step);
    offer.offered(|quest| self::state(states, quest).bits()) && need <= progress
}

#[cfg(test)]
mod tests {
    use super::*;

    fn available(states: &mut BTreeMap<i32, u8>, quest: u16) {
        states.insert(i32::from(quest), 1);
    }

    #[test]
    fn a_quest_is_offered_accepted_and_completed() {
        let mut states = BTreeMap::new();
        let mut log = Vec::new();
        assert_eq!(offer(&mut states, 11), Ok(true));
        assert_eq!(state(&states, 11), QuestState::Available);
        let entry = accept(&mut states, &mut log, 11).expect("the quest is on offer");
        assert_eq!(entry.word, 11 | ACCEPTED_BIT);
        assert_eq!(state(&states, 11), QuestState::Accepted);
        assert_eq!(log.len(), 1);
        assert_eq!(complete(&mut states, &mut log, 11), Ok(Some(entry)));
        assert_eq!(state(&states, 11), QuestState::Completed);
        assert!(log.is_empty());
    }

    #[test]
    fn the_flag_bits_survive_a_transition() {
        let mut states = BTreeMap::new();
        // State 1 with bits 2 and 3 set (`Quest_SetState` keeps them).
        states.insert(7, 0b1101);
        let mut log = Vec::new();
        assert_eq!(
            accept(&mut states, &mut log, 7).map(|_| ()),
            Ok(()),
            "state 1 is available"
        );
        assert_eq!(states[&7], 0b1110);
        assert!(complete(&mut states, &mut log, 7).unwrap().is_some());
        assert_eq!(states[&7], 0b1111);
    }

    #[test]
    fn a_cancel_returns_the_quest_to_the_offer_list() {
        let mut states = BTreeMap::new();
        let mut log = Vec::new();
        available(&mut states, 3);
        accept(&mut states, &mut log, 3).expect("accepted");
        assert!(cancel(&mut states, &mut log, 3).unwrap().is_some());
        assert_eq!(state(&states, 3), QuestState::Available);
        assert!(log.is_empty());
    }

    #[test]
    fn the_log_takes_eight_quests_and_no_duplicate() {
        let mut states = BTreeMap::new();
        let mut log = Vec::new();
        for quest in 0..8u16 {
            available(&mut states, quest);
            accept(&mut states, &mut log, quest).expect("room for eight");
        }
        available(&mut states, 8);
        assert_eq!(
            accept(&mut states, &mut log, 8),
            Err(QuestError::LogFull(8))
        );
        // Already on the log (and no longer available): the original refuses both ways.
        assert!(accept(&mut states, &mut log, 0).is_err());
        assert_eq!(log.len(), LOG_CAPACITY);
        // The original keeps the entries sorted by quest id.
        assert!(
            log.windows(2)
                .all(|pair| pair[0].word & 0x1ff < pair[1].word & 0x1ff)
        );
    }

    #[test]
    fn out_of_range_quests_are_refused() {
        let mut states = BTreeMap::new();
        let mut log = Vec::new();
        assert_eq!(offer(&mut states, 0xcc), Err(QuestError::OutOfRange(0xcc)));
        assert_eq!(
            accept(&mut states, &mut log, 0xcc),
            Err(QuestError::OutOfRange(0xcc))
        );
        assert_eq!(state(&states, 0xcc), QuestState::Unavailable);
    }
}
