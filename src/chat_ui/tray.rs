//! The tray of what the agent left running (`b1422`; Paseo 0.16 and Zeron 0.3 put the background programs of an agent in the open, one row each with
//! a Stop, and keep them there after the turn is over): ONE quiet block above the field that lists the programs the Thread's agent started and that
//! are still there, and that has no room at all while there is none.
//!
//! The data is not new. What a Thread left running is read where the agent's program is known (the engine reads the processes below the adapter,
//! `running::scan`, and tells the window when the list changes: `Event::Running`, `ChatLog::running`); a program that the agent WAITS for in its
//! current call is not left behind and is not a row (`running::Watch::look`). This file is the window's side of it: what a row says, how many rows
//! there are, and which program a press is for. Everything here is data in and data out, so that a test makes the list up, hostile as it likes. The
//! drawing is `tray_view.rs`.
//!
//! The window does not trust the list it is told. A name is made one plain line and cut whole at a letter count (a newline, a control character, a
//! character that turns the text round are out), a program that is told twice is one row, a number that no program has is no row, and the press is
//! matched against the list as it is NOW by the program's number and its start together: a number that another program was given a moment later
//! is not the one that was drawn.

use crate::running::{Left, StopState};
use std::collections::BTreeSet;

/// How many rows the tray draws; the programs after them are one line, `and 3 more`.
pub(super) const MOST_ROWS: usize = 5;

/// How many letters of a program's name a row keeps: its own name and the first words after it (the engine cut it at 80 already).
const LABEL_MOST: usize = 60;

/// How many letters of the reason that a Stop could not be sent a row keeps.
const WHY_MOST: usize = 80;

/// The tray reads the list again, and so draws how long each program has been there again, every this many seconds of the Thread's own
/// ticker, which is a second long, and only while it has a row. A Thread that has nothing running draws nothing for it.
pub(super) const READ_EVERY: u32 = 3;

/// A program is named by its number and the second it began in: a number is given to another program when one ends.
pub(super) type Key = (i32, u64);

/// One program of the tray.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Row {
    pub(super) key: Key,
    /// What the row calls it: the name that the system gives it, with the first words after the name where it is a runner (`npm run dev`).
    pub(super) label: String,
    /// When it began, in whole seconds since 1970: how long it has been there is counted with the window's own clock.
    pub(super) since: u64,
    /// How far a Stop that was pressed has got, with its reason made plain.
    pub(super) stop: StopState,
}

/// The tray as it stands: the rows it draws, oldest first, and how many programs there are after them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Tray {
    pub(super) rows: Vec<Row>,
    pub(super) more: usize,
}

impl Tray {
    /// The tray of the programs a Thread was told of. Each program is listed once (a program told twice is one row), oldest first, and a number
    /// that cannot be a program's (zero or less: a signal to it would reach a whole group, or every program there is) is no row at all.
    pub(super) fn of(left: &[Left]) -> Tray {
        let mut told = BTreeSet::new();
        let mut each: Vec<&Left> = left.iter().filter(|one| one.pid > 0 && told.insert((one.pid, one.since))).collect();
        each.sort_by_key(|one| (one.since, one.pid));
        let more = each.len().saturating_sub(MOST_ROWS);
        Tray { rows: each.into_iter().take(MOST_ROWS).map(Row::of).collect(), more }
    }

    pub(super) fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    /// The program that a press on the Stop of the row `key` is for, found in THIS list, which is the Thread's as it is at the moment of the press and
    /// not the one that was drawn: a program that ended since is not there, and a number that was given to another program since does not match the
    /// start that was drawn, so the press is for nobody. A program that was asked to stop a moment ago has no Stop to press.
    pub(super) fn press(&self, key: Key) -> Option<i32> {
        self.rows.iter().find(|row| row.key == key).filter(|row| row.offers_a_press()).map(|row| row.key.0)
    }
}

impl Row {
    fn of(left: &Left) -> Row {
        let label = crate::wire::tidy(&left.name, LABEL_MOST).unwrap_or_else(|| crate::words_running::PROCESSES.unnamed.to_string());
        let stop = match &left.stop {
            StopState::Failed { why } => StopState::Failed { why: crate::wire::tidy(why, WHY_MOST).unwrap_or_default() },
            other => other.clone(),
        };
        Row { key: (left.pid, left.since), label, since: left.since, stop }
    }

    /// Whether the row has a button: the first press asks the program to end, `Stop anyway` ends it with no asking once the wait is over, and a
    /// signal that could not be sent may be sent again. Between the ask and the wait there is nothing to press.
    pub(super) fn offers_a_press(&self) -> bool {
        !matches!(self.stop, StopState::Asked)
    }

    /// Whether the button is there at rest and not only where the pointer or the keyboard is: a program that did not end when it was asked is
    /// the thing the person is looking at, and what to press next is shown with the words that say so.
    pub(super) fn shows_its_press(&self) -> bool {
        matches!(self.stop, StopState::Stuck | StopState::Failed { .. })
    }
}

/// Whether the Thread's second `n` (counted from when it was opened) is one at which the tray is drawn again.
pub(super) fn is_read_second(n: u32) -> bool {
    n.is_multiple_of(READ_EVERY)
}

/// Whether a tray may stand: the agent's program is up (a Thread whose program ended has nobody to take a Stop, and what it listed is no longer
/// read), the Thread is not a picture that is kept, and no question of the agent's has the place over the field.
pub(super) fn may_stand(over: bool, kept: bool, asking: bool) -> bool {
    !over && !kept && !asking
}

/// Whether the tray stands in the place of the chip `Running 2` of the row over the field. It does: the same programs are listed in the open, and
/// the chip is for where they are not (retired with its card when the tray is kept; `running_count`, which the chip counts with, asks `chip_count`).
const REPLACES_CHIP: bool = true;

#[cfg(test)]
thread_local! {
    /// A test of the chip's own card puts the chip back (`ChipBack`), so that what the card does is still pinned while it is in the code.
    static CHIP_BACK: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Whether the tray is drawn. When the chip is the one that says the programs (`REPLACES_CHIP` turned off, or a test of the chip's card) the tray is
/// not: the same programs are never said twice, and a card of the chip that lies over the tray would be pressed through.
pub(super) fn stands() -> bool {
    #[cfg(test)]
    if CHIP_BACK.with(std::cell::Cell::get) {
        return false;
    }
    REPLACES_CHIP
}

/// What the chip over the field counts: the programs, where the tray does not already say them.
pub(super) fn chip_count(running: usize) -> usize {
    if stands() { 0 } else { running }
}

/// Puts the chip back for as long as it lives, for a test of the chip's card; the flag of the process goes back where it was when the test ends,
/// also when an assertion fails.
#[cfg(test)]
pub(crate) struct ChipBack;

#[cfg(test)]
impl ChipBack {
    pub(crate) fn put() -> ChipBack {
        CHIP_BACK.with(|back| back.set(true));
        ChipBack
    }
}

#[cfg(test)]
impl Drop for ChipBack {
    fn drop(&mut self) {
        CHIP_BACK.with(|back| back.set(false));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat_ui::running_card::stop_words;
    use crate::theme::{Appearance, Theme};

    fn left(pid: i32, since: u64, name: &str) -> Left {
        Left { pid, name: name.into(), folder: None, since, tail: Vec::new(), stop: StopState::Running }
    }

    fn many(n: i32) -> Vec<Left> {
        (1..=n).map(|pid| left(pid, 1_700_000_000 + pid as u64, &format!("sleep {pid}"))).collect()
    }

    #[test]
    fn a_tray_with_nothing_in_it_has_no_row_and_no_more() {
        let tray = Tray::of(&[]);
        assert!(tray.is_empty() && tray.more == 0 && tray == Tray::default());
    }

    #[test]
    fn one_program_is_one_row_with_its_name_and_when_it_began() {
        let tray = Tray::of(&[left(4101, 1_700_000_000, "npm run dev")]);
        assert_eq!(tray.rows.len(), 1);
        assert_eq!(tray.more, 0);
        assert_eq!((tray.rows[0].key, tray.rows[0].label.as_str(), tray.rows[0].since), ((4101, 1_700_000_000), "npm run dev", 1_700_000_000));
    }

    #[test]
    fn five_programs_are_five_rows_and_a_sixth_is_the_line_that_counts_the_rest() {
        assert_eq!((Tray::of(&many(5)).rows.len(), Tray::of(&many(5)).more), (5, 0), "five fill the tray and say nothing more");
        let eight = Tray::of(&many(8));
        assert_eq!((eight.rows.len(), eight.more), (MOST_ROWS, 3), "eight are five rows and `and 3 more`");
        assert_eq!(eight.rows.iter().map(|row| row.key.0).collect::<Vec<_>>(), [1, 2, 3, 4, 5], "the oldest are the rows: the ones that were left first");
        assert_eq!(Tray::of(&many(6)).more, 1);
    }

    #[test]
    fn two_hundred_programs_are_five_rows_and_the_count_of_the_rest_and_cost_nothing_to_draw() {
        let tray = Tray::of(&many(200));
        assert_eq!((tray.rows.len(), tray.more), (MOST_ROWS, 195));
        let mut hostile = many(200);
        hostile.iter_mut().for_each(|one| one.name = "x".repeat(10_000));
        let tray = Tray::of(&hostile);
        assert!(tray.rows.iter().all(|row| row.label.chars().count() <= LABEL_MOST), "only the rows that are drawn are made, and each is cut");
    }

    #[test]
    fn the_rows_are_oldest_first_whatever_order_they_were_told_in() {
        let told = vec![left(30, 1_700_000_300, "c"), left(10, 1_700_000_100, "a"), left(20, 1_700_000_100, "b")];
        let tray = Tray::of(&told);
        assert_eq!(tray.rows.iter().map(|row| row.key.0).collect::<Vec<_>>(), [10, 20, 30], "by the second it began in, and by the number for the same second");
    }

    #[test]
    fn a_name_of_ten_thousand_letters_is_one_short_line_that_ends_in_an_ellipsis() {
        let tray = Tray::of(&[left(1, 5, &"a".repeat(10_000))]);
        let label = &tray.rows[0].label;
        assert_eq!(label.chars().count(), LABEL_MOST, "cut to the count, the ellipsis is one of the letters: {label:?}");
        assert!(label.ends_with('\u{2026}'));
        let family = "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}\u{200d}\u{1f466}";
        // The family is seven chars and begins at letter 56 of 60: it does not fit whole, so none of it is there (half a family is worse than none).
        let tray = Tray::of(&[left(2, 5, &format!("{}{family}", "a".repeat(LABEL_MOST - 4)))]);
        assert_eq!(tray.rows[0].label, format!("{}\u{2026}", "a".repeat(LABEL_MOST - 4)), "a family is whole or it is not there");
    }

    #[test]
    fn a_name_with_a_newline_a_control_or_a_character_that_turns_the_text_round_is_one_plain_line() {
        let tray = Tray::of(&[left(1, 5, "npm run\ndev\r\n--port\t3000\u{1b}[31m\u{7}\u{0}"), left(2, 6, "file\u{202e}gpj.exe"), left(3, 7, "   \n\t  ")]);
        assert_eq!(tray.rows[0].label, "npm run dev --port 3000 [31m", "a newline and a tab are a space, an escape and a bell are not shown");
        assert!(!tray.rows[1].label.contains('\u{202e}'), "a right-to-left override would turn the end of a name round: {:?}", tray.rows[1].label);
        assert_eq!(tray.rows[2].label, crate::words_running::PROCESSES.unnamed, "a name of nothing but space is not a blank row");
        for row in &tray.rows {
            assert!(!row.label.chars().any(char::is_control), "{:?}", row.label);
        }
    }

    #[test]
    fn a_program_that_is_told_twice_is_one_row_and_two_that_share_a_name_are_two() {
        let one = left(4101, 1_700_000_000, "npm run dev");
        assert_eq!(Tray::of(&[one.clone(), one.clone(), one.clone()]).rows.len(), 1, "the same number and start is the same program");
        let twice = Tray::of(&[left(1, 5, "sleep 600"), left(2, 6, "sleep 600")]);
        assert_eq!(twice.rows.len(), 2, "two programs with one name are two programs");
        assert_ne!(twice.rows[0].key, twice.rows[1].key);
    }

    #[test]
    fn a_number_that_no_program_has_is_no_row_because_a_signal_to_it_would_reach_a_whole_group() {
        let tray = Tray::of(&[left(0, 5, "zero"), left(-1, 5, "every program"), left(-4101, 5, "a group"), left(7, 5, "real")]);
        assert_eq!(tray.rows.iter().map(|row| row.key.0).collect::<Vec<_>>(), [7]);
        assert_eq!(tray.more, 0, "and they are not counted in the rest");
        assert_eq!(tray.press((0, 5)), None);
        assert_eq!(tray.press((-1, 5)), None);
    }

    #[test]
    fn a_program_that_ends_between_two_reads_is_gone_with_its_row_and_a_press_that_was_drawn_for_it_is_for_nobody() {
        let before = Tray::of(&many(3));
        let drawn = before.rows[1].key;
        assert_eq!(before.press(drawn), Some(2), "while it runs the press is for it");
        let after = Tray::of(&[many(3)[0].clone(), many(3)[2].clone()]);
        assert_eq!(after.rows.len(), 2);
        assert_eq!(after.press(drawn), None, "it ended between the draw and the press: nothing is told, and nobody else is stopped");
        assert_eq!(Tray::of(&[]).press(drawn), None, "the last one ended: no tray, no press");
    }

    #[test]
    fn a_number_that_another_program_was_given_a_moment_later_is_not_the_program_that_was_drawn() {
        let drawn = Tray::of(&[left(4101, 1_700_000_000, "npm run dev")]).rows[0].key;
        let reused = Tray::of(&[left(4101, 1_700_000_300, "vim notes.md")]);
        assert_eq!(reused.rows.len(), 1, "the new program is a row of its own");
        assert_ne!(reused.rows[0].key, drawn);
        assert_eq!(reused.press(drawn), None, "the press that was drawn for the old one does not reach the new one");
        assert_eq!(reused.press(reused.rows[0].key), Some(4101));
    }

    #[test]
    fn two_programs_told_with_one_number_and_two_starts_are_two_rows_each_pressed_by_its_own_start() {
        let tray = Tray::of(&[left(9, 1_700_000_000, "old"), left(9, 1_700_000_050, "new")]);
        assert_eq!(tray.rows.len(), 2);
        assert_eq!((tray.press((9, 1_700_000_000)), tray.press((9, 1_700_000_050)), tray.press((9, 1_700_000_999))), (Some(9), Some(9), None));
    }

    #[test]
    fn a_program_that_is_hidden_behind_the_rest_has_no_stop_to_press() {
        let tray = Tray::of(&many(8));
        assert_eq!(tray.press((8, 1_700_000_008)), None, "it is one of `and 3 more`: a row is what has a button");
        assert_eq!(tray.press((5, 1_700_000_005)), Some(5));
    }

    #[test]
    fn a_stop_that_was_asked_has_nothing_to_press_until_the_wait_is_over_and_a_failed_one_may_be_tried_again() {
        let mut told = many(4);
        told[0].stop = StopState::Running;
        told[1].stop = StopState::Asked;
        told[2].stop = StopState::Stuck;
        told[3].stop = StopState::Failed { why: "not allowed".into() };
        let tray = Tray::of(&told);
        let pressed: Vec<Option<i32>> = tray.rows.iter().map(|row| tray.press(row.key)).collect();
        assert_eq!(pressed, [Some(1), None, Some(3), Some(4)]);
        let shown: Vec<bool> = tray.rows.iter().map(Row::shows_its_press).collect();
        assert_eq!(shown, [false, false, true, true], "the button is there at rest only where the first press did not end it");
    }

    #[test]
    fn what_a_row_offers_is_what_the_card_of_a_stop_says_for_every_state_so_that_the_two_cannot_part() {
        let theme = Theme::new(Appearance::Dark);
        let states = [StopState::Running, StopState::Asked, StopState::Stuck, StopState::Failed { why: "no".into() }];
        for stop in states {
            let row = Row { key: (1, 1), label: "x".into(), since: 1, stop: stop.clone() };
            let (_, _, button) = stop_words(&stop, theme);
            assert_eq!(row.offers_a_press(), button.is_some(), "{stop:?}");
        }
    }

    #[test]
    fn a_reason_that_a_stop_could_not_be_sent_is_one_short_line_and_a_reason_of_nothing_is_none() {
        let mut told = left(1, 5, "x");
        told.stop = StopState::Failed { why: format!("{}\nsecond line\u{202e}", "z".repeat(500)) };
        let tray = Tray::of(&[told]);
        let StopState::Failed { why } = &tray.rows[0].stop else { panic!("{:?}", tray.rows[0].stop) };
        assert!(why.chars().count() <= WHY_MOST && !why.contains('\n') && !why.contains('\u{202e}'), "{why:?}");
        let mut blank = left(2, 6, "y");
        blank.stop = StopState::Failed { why: " \n ".into() };
        assert_eq!(Tray::of(&[blank]).rows[0].stop, StopState::Failed { why: String::new() });
    }

    #[test]
    fn the_tray_is_read_again_every_third_second_and_stands_only_where_a_stop_can_be_taken() {
        let seconds: Vec<u32> = (1..=9).filter(|n| is_read_second(*n)).collect();
        assert_eq!(seconds, [3, 6, 9]);
        assert!(may_stand(false, false, false));
        assert!(!may_stand(true, false, false), "the agent's program ended: nobody takes a Stop");
        assert!(!may_stand(false, true, false), "a Thread kept as a picture");
        assert!(!may_stand(false, false, true), "a question has the place over the field");
    }

    #[test]
    fn the_chip_counts_nothing_where_the_tray_says_the_programs_and_a_test_of_its_card_puts_it_back() {
        assert_eq!(chip_count(3), 0);
        assert!(stands());
        {
            let _back = ChipBack::put();
            assert_eq!(chip_count(3), 3);
            assert!(!stands(), "the chip and the tray never say the same programs together");
        }
        assert_eq!(chip_count(3), 0, "and it goes where it was when the test ends");
        assert!(stands());
    }
}
