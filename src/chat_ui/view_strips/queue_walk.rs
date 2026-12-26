//! The keyboard among the lines that wait (Cursor's `queueRow*` commands, with the card of the queue as the place of them): Up in the field, where nothing is written or the caret is at its very start,
//! opens the card of the queue and puts the keyboard on its last line, which is lit as a line under the pointer is, with its menu and its cross showing. Up and Down go from line to line (Down from the
//! last gives the keyboard back to the field);
//! Escape shuts the card and gives the keyboard back to the field without stopping the agent;
//! Right takes the line back into the field to be changed (`queue_edit`);
//! Command-Backspace (Control-Backspace on a PC) takes it out of the queue without telling the agent (`unqueue`, what the cross does);
//! Shift-Up and Shift-Down move it one place up or down (`queue_move`, what `Move up` and `Move down` in its menu do), and the keyboard stays on it;
//! and Enter or Space says it now (`queue_send_now`: `Steer` or `Send now`, the word at its right); a line that waits for the agent to come up has no turn to be put before, and the Thread says
//! what it waits for.
//!
//! Up goes to the lines before it goes to the history of what was sent: while something waits, the key that brought the last message back is the lines' (the history is the key's again when nothing waits,
//! and where words are written the key is the editor's, so a message that was brought back is walked through as it was).
//!
//! The line that the keyboard is on is known by its words and the row that it was in, never by the row alone: a line that goes (taken out, or said now) leaves the next one in its row, and a queue that
//! was moved by hand or by the program keeps the keyboard on the same words (`find`).

use super::*;
use crate::chat_ui::foot_row::{Kind, Slot};

/// The line that the keyboard is on among those that wait: its words, and the row that it was in when it was last looked for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::chat_ui) struct On {
    row: usize,
    text: String,
    files: Vec<String>,
    owner: crate::send_policy::Who,
}

/// The keys of the lines, as the actions that the keymap binds to them (`app::queue_keys`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::chat_ui) enum Key {
    Up,
    Down,
    Exit,
    Edit,
    Remove,
    Send,
    MoveUp,
    MoveDown,
    Pick,
    Combine,
    Split,
}

/// Where an arrow goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Goes {
    /// To this row.
    To(usize),
    /// Down from the last row: back to the field.
    Field,
}

/// The row where the keyboard comes in from the field: the last, which is the nearest to the field. None where nothing waits.
pub(super) fn entry(rows: usize) -> Option<usize> {
    rows.checked_sub(1)
}

/// Where an arrow goes from `row` among `rows`: Up stops at the first row, and Down from the last is the field.
pub(super) fn go(row: usize, down: bool, rows: usize) -> Goes {
    if !down {
        return Goes::To(row.saturating_sub(1).min(rows.saturating_sub(1)));
    }
    if row + 1 < rows { Goes::To(row + 1) } else { Goes::Field }
}

/// The place that the line at `place` goes to when it moves one place up or down among the `total` that wait, or none where it is at the end of its group: the lines from `first_held` on wait for the
/// agent to come up and are moved among themselves, never into the queue of the agent, and those before them the other way round (the rule of `Move up` and `Move down` in the menu of a line).
pub(in crate::chat_ui) fn moved_to(place: usize, down: bool, total: usize, first_held: usize) -> Option<usize> {
    let (from, to) = if place >= first_held { (first_held, total) } else { (0, first_held) };
    if down { (place + 1 < to).then_some(place + 1) } else { (place > from).then(|| place - 1) }
}

impl On {
    fn at(row: usize, rows: &[(usize, String, Vec<String>)], owner: crate::send_policy::Who) -> Self {
        Self { row, text: rows[row].1.clone(), files: rows[row].2.clone(), owner }
    }

    /// The highlight can fall back to a neighbour after a drain. Only an
    /// actual match can receive a command from the previous frame.
    fn locate(&self, rows: &[(usize, String, Vec<String>)]) -> Option<usize> {
        rows.iter().enumerate().filter(|(_, (_, text, files))| text == &self.text && files == &self.files)
            .map(|(row, _)| row).min_by_key(|row| row.abs_diff(self.row))
    }

    fn current(&self, owner: &crate::send_policy::Who, rows: &[(usize, String, Vec<String>)]) -> bool {
        &self.owner == owner && self.locate(rows).is_some()
    }

    fn find(&self, rows: &[(usize, String, Vec<String>)]) -> Option<usize> {
        self.locate(rows).or_else(|| rows.len().checked_sub(1).map(|last| self.row.min(last)))
    }
}

impl ChatView {
    /// The row that is lit in this frame among `rows` (the lines that wait, as `queued_lines` gives them): none where the keyboard is not among the lines.
    pub(in crate::chat_ui) fn queue_lit(&self, rows: &[(usize, String, Vec<String>)]) -> Option<usize> {
        let on = self.queue_walk.as_ref()?;
        on.find(rows)
    }

    /// The card of the queue as the keys of the lines find it: the handle that holds the keyboard while they are walked, the key context that the keys are bound in (`app::queue_keys`), and the action of each key.
    pub(in crate::chat_ui) fn queue_keyed(&self, card: AnyElement, cx: &mut Context<Self>) -> AnyElement {
        div()
            .id("chat-queue-rows")
            .w_full()
            .track_focus(&self.queue_focus)
            .key_context("QueueRows")
            .on_action(cx.listener(|this, _: &crate::actions::QueueRowUp, window, cx| this.queue_walk_key(Key::Up, window, cx)))
            .on_action(cx.listener(|this, _: &crate::actions::QueueRowDown, window, cx| this.queue_walk_key(Key::Down, window, cx)))
            .on_action(cx.listener(|this, _: &crate::actions::QueueRowExit, window, cx| this.queue_walk_key(Key::Exit, window, cx)))
            .on_action(cx.listener(|this, _: &crate::actions::QueueRowEdit, window, cx| this.queue_walk_key(Key::Edit, window, cx)))
            .on_action(cx.listener(|this, _: &crate::actions::QueueRowRemove, window, cx| this.queue_walk_key(Key::Remove, window, cx)))
            .on_action(cx.listener(|this, _: &crate::actions::QueueRowSend, window, cx| this.queue_walk_key(Key::Send, window, cx)))
            .on_action(cx.listener(|this, _: &crate::actions::QueueRowMoveUp, window, cx| this.queue_walk_key(Key::MoveUp, window, cx)))
            .on_action(cx.listener(|this, _: &crate::actions::QueueRowMoveDown, window, cx| this.queue_walk_key(Key::MoveDown, window, cx)))
            .on_action(cx.listener(|this, _: &crate::actions::QueueRowPick, window, cx| this.queue_walk_key(Key::Pick, window, cx)))
            .on_action(cx.listener(|this, _: &crate::actions::QueueRowCombine, window, cx| this.queue_walk_key(Key::Combine, window, cx)))
            .on_action(cx.listener(|this, _: &crate::actions::QueueRowSplit, window, cx| this.queue_walk_key(Key::Split, window, cx)))
            .child(card)
            .into_any_element()
    }

    /// Up in the field: the keyboard goes into the lines that wait, on the last of them, and the card that lists them is opened where it was shut. Whether the key was the queue's; where it was not it is
    /// the history's or the editor's: nothing waits, or what is written is not left behind by the key (the caret is not at its start), or the field holds a message that the arrows brought back.
    pub(in crate::chat_ui) fn queue_enter(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let (field, cursor) = {
            let composer = self.composer.read(cx);
            (composer.value().to_string(), composer.cursor())
        };
        if (!field.trim().is_empty() && cursor != 0) || self.recall.shown(&field).is_some() {
            return false;
        }
        let (rows, _) = self.queued_lines(cx);
        let Some(row) = entry(rows.len()) else { return false };
        if !self.pills.foot.hold.is_open(Kind::Queue) {
            self.foot_toggle(Slot::Chip(Kind::Queue), cx);
        }
        self.queue_walk = Some(On::at(row, &rows, self.who_now(cx)));
        window.focus(&self.queue_focus, cx);
        cx.notify();
        true
    }

    /// The keyboard leaves the lines and goes back to the field, where it came from: the walk is over, or the card that held it went.
    pub(in crate::chat_ui) fn queue_walk_ends(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.queue_walk = None;
        if self.queue_focus.is_focused(window) {
            self.focus.focus(window, cx);
        }
        cx.notify();
    }

    /// A key of the lines, while the keyboard is on them.
    pub(in crate::chat_ui) fn queue_walk_key(&mut self, key: Key, window: &mut Window, cx: &mut Context<Self>) {
        // Only while the keyboard is on the lines: a button of the card that has it (Tab brought it there) has these keys too, through the card that holds it, and they are not for that button.
        if self.queue_walk.is_none() || !self.queue_focus.is_focused(window) {
            cx.propagate();
            return;
        }
        let (rows, first_held) = self.queued_lines(cx);
        let Some(row) = self.queue_lit(&rows) else {
            // Nothing waits any more (the agent took the lines up): the keyboard goes back to the field.
            self.queue_walk_ends(window, cx);
            return;
        };
        let Some(on) = &self.queue_walk else { return };
        if !matches!(key, Key::Up | Key::Down | Key::Exit) && !on.current(&self.who_now(cx), &rows) {
            self.queue_walk_ends(window, cx);
            return;
        }
        let (place, text, files) = rows[row].clone();
        match key {
            Key::Up | Key::Down => match go(row, key == Key::Down, rows.len()) {
                Goes::To(next) => self.queue_walk = Some(On::at(next, &rows, self.who_now(cx))),
                Goes::Field => self.queue_walk_ends(window, cx),
            },
            Key::Exit => {
                // Lines that are picked, or a split that is asked about, are put away first: the card goes with the next press.
                if !self.queue_pick_clear(cx) {
                    // The card is what Up opened: it goes, and the key is not the stop of the agent.
                    self.foot_close(cx);
                    self.queue_walk_ends(window, cx);
                }
            }
            Key::Edit => {
                self.queue_edit(place, text, files, window, cx);
                // Where the line could not be taken back, the keyboard still goes to the field.
                self.queue_walk_ends(window, cx);
            }
            Key::Remove => {
                self.unqueue(place, text, cx);
                // The keyboard stays among the lines that are left, on the one that came up into this row or, where it was the last, on the one above; with none left it is the field's.
                let (left, _) = self.queued_lines(cx);
                match left.len().checked_sub(1) {
                    Some(last) => self.queue_walk = Some(On::at(row.min(last), &left, self.who_now(cx))),
                    None => self.queue_walk_ends(window, cx),
                }
            }
            Key::Send => {
                // A line that waits for the agent to come up has no turn to be put before (its row has no `Send now`): it is not said now, and the key answers what the line waits for.
                if place < first_held {
                    self.queue_send_now(place, text, cx);
                } else {
                    self.quiet(tr!(crate::chat_ui::held::WAITS_FOR_THE_AGENT), cx);
                }
            }
            Key::MoveUp | Key::MoveDown => {
                // The line goes where its menu would take it, and the keyboard goes with it: the walk knows a line by its words. At the end of its group the key does nothing.
                if let Some(to) = moved_to(place, key == Key::MoveDown, rows.len(), first_held) {
                    self.queue_move(place, to, cx);
                    self.queue_walk = Some(On { row: to, text, files, owner: self.who_now(cx) });
                }
            }
            // Only the lines that the program holds and has named are combined or split: a line that waits for the agent to come up says nothing and the key leaves it as it is.
            Key::Pick if place < first_held => self.queue_pick_row(row, queue_join::How::Toggle, cx),
            Key::Combine => self.queue_combine(cx),
            Key::Split if place < first_held => self.queue_split_row(row, cx),
            Key::Pick | Key::Split => {}
        }
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn find(on: &On, words: &[&str]) -> Option<usize> {
        let rows: Vec<_> = words.iter().enumerate().map(|(i, word)| (i, word.to_string(), vec![])).collect();
        on.find(&rows)
    }

    #[test]
    fn equal_captions_follow_the_complete_attachment_list() {
        let mut rows = vec![(0, String::new(), vec!["a".into(), "b".into()]), (1, String::new(), vec!["b".into()])];
        let selected = On::at(0, &rows, Default::default());
        let mut other = selected.owner.clone();
        other.agent.push('x');
        assert!(!selected.current(&other, &rows));
        assert!(selected.current(&selected.owner, &rows));
        rows.swap(0, 1);
        assert_eq!(selected.locate(&rows), Some(1));
        rows.pop();
        assert_eq!(selected.locate(&rows), None);
    }

    fn on(row: usize, text: &str) -> On {
        On { row, text: text.to_string(), files: vec![], owner: Default::default() }
    }

    #[test]
    fn the_keyboard_comes_in_at_the_last_line_and_where_nothing_waits_it_does_not_come_in() {
        assert_eq!(entry(3), Some(2));
        assert_eq!(entry(1), Some(0));
        assert_eq!(entry(0), None);
    }

    #[test]
    fn up_stops_at_the_first_line_and_down_from_the_last_is_the_field() {
        assert_eq!(go(2, false, 3), Goes::To(1));
        assert_eq!(go(1, false, 3), Goes::To(0));
        assert_eq!(go(0, false, 3), Goes::To(0), "no line above the first: it stays");
        assert_eq!(go(0, true, 3), Goes::To(1));
        assert_eq!(go(1, true, 3), Goes::To(2));
        assert_eq!(go(2, true, 3), Goes::Field, "no line under the last: the keyboard goes back to the field");
        assert_eq!(go(0, true, 1), Goes::Field);
        assert_eq!(go(5, false, 3), Goes::To(2), "a row that is past the last (the queue shrank) is brought in");
    }

    #[test]
    fn a_line_moves_one_place_within_its_own_group_and_never_past_the_end_of_it() {
        // Four lines: the first two are the agent's queue, the last two wait for the agent to come up.
        assert_eq!(moved_to(0, false, 4, 2), None, "nothing above the first line");
        assert_eq!(moved_to(0, true, 4, 2), Some(1));
        assert_eq!(moved_to(1, false, 4, 2), Some(0));
        assert_eq!(moved_to(1, true, 4, 2), None, "the last of the agent's queue does not go down among those that wait for the agent to come up");
        assert_eq!(moved_to(2, false, 4, 2), None, "and the first of those does not go up into the queue");
        assert_eq!(moved_to(2, true, 4, 2), Some(3));
        assert_eq!(moved_to(3, true, 4, 2), None);
        // Nothing waits for the agent to come up: one group.
        assert_eq!(moved_to(2, true, 3, 3), None);
        assert_eq!(moved_to(2, false, 3, 3), Some(1));
    }

    #[test]
    fn the_line_is_found_by_its_words_nearest_to_where_it_was_and_by_its_row_where_its_words_are_gone() {
        let words = ["one", "two", "three"];
        assert_eq!(find(&on(1, "two"), &words), Some(1));
        assert_eq!(find(&on(0, "three"), &words), Some(2), "the queue was moved: the keyboard follows the words");
        // Two lines with the same words: the one nearest to where it was.
        assert_eq!(find(&on(2, "ok"), &["ok", "x", "ok"]), Some(2));
        assert_eq!(find(&on(1, "ok"), &["ok", "x", "ok"]), Some(0), "a tie goes to the first");
        // The line went: the next line is in its row, and past the last it is the last.
        assert_eq!(find(&on(1, "two"), &["one", "three"]), Some(1));
        assert_eq!(find(&on(2, "three"), &["one", "two"]), Some(1));
        assert_eq!(find(&on(0, "one"), &[]), None, "nothing waits");
    }
}
