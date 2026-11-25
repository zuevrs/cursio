//! The archives of the last seconds, kept so that Command-Z can take them back (b3724). The line that follows a press of Archive stays five seconds
//! (`notice::UNDO_LINE`); the key stays seven, counted from the press and counted again from each Command-Z that took one back, so that a person who
//! put three sessions away in a row takes them back one after the other. Past that the key is the panes' again: a Command-Z that no archive is
//! waiting for is let go on to whatever would have had it, and nothing here is kept longer than the seven seconds.
//!
//! A press that put several sessions away at once (`Archive all`, `Archive older sessions`: b3703, b3704) is ONE entry, a group: one Command-Z takes the whole group back, as one
//! Undo of its line does.
//!
//! Shift-Command-Z puts an archive away again (b3604): the one that an undo took back LAST first, then the one taken back before it, so two undos are redone in the order they were done in
//! the other way round. It is the step straight after an undo and nothing else: a new press of Archive empties what can be redone, and so do the seven seconds, which begin again with each
//! undo and each redo.
//!
//! The history is a plain list of the presses (the sessions and how each stood before the press) with the moment the key stops; it knows no window, so
//! that the rule is read and tried without one.

use super::Archiving;
use std::time::{Duration, Instant};

/// How long the key takes an archive back: from the press of Archive, and from each Command-Z that took one back.
pub(in crate::workspace) const KEYS_FOR: Duration = Duration::from_secs(7);

/// One press of Archive: the session, and how it stood before the press (what the Undo of its line puts back).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::workspace) struct Pressed<'a> {
    pub(in crate::workspace) key: &'a str,
    pub(in crate::workspace) before: Archiving,
}

/// What one press put away: the sessions, each with how it stood before. One session for a press of the button of a row.
pub(in crate::workspace) type Group = Vec<(String, Archiving)>;

fn group_of(presses: &[Pressed<'_>]) -> Group {
    presses.iter().map(|press| (press.key.to_string(), press.before)).collect()
}

/// The presses of Archive that the key can still take back, the newest last.
#[derive(Debug, Default)]
pub(in crate::workspace) struct History {
    presses: Vec<Group>,
    /// What an undo took back and nothing has been done since, the one taken back last at the end: what Shift-Command-Z puts away again, newest undone first. A new press of Archive empties it.
    undone: Vec<Group>,
    /// When the key stops taking them back: seven seconds after the last press of Archive, the last Command-Z that took one back or the last Shift-Command-Z that put one away again.
    until: Option<Instant>,
}

impl History {
    /// A press of Archive at `now`. The seven seconds begin again, for this press and for the ones before it.
    pub(in crate::workspace) fn pressed(&mut self, press: Pressed<'_>, now: Instant) {
        self.pressed_together(&[press], now);
    }

    /// One press that put these sessions away together, at `now`: a single entry that the key takes back whole. None is no press. A press is a new action, so what an undo had taken back is
    /// no longer the step straight after it and cannot be redone.
    pub(in crate::workspace) fn pressed_together(&mut self, presses: &[Pressed<'_>], now: Instant) {
        self.forget_if_over(now);
        if presses.is_empty() {
            return;
        }
        self.undone.clear();
        self.presses.push(group_of(presses));
        self.until = Some(now + KEYS_FOR);
    }

    /// The sessions of a press that Shift-Command-Z put away again, at `now`: an entry that Command-Z takes back as it takes back any press of Archive. What is still to be redone stays as it was,
    /// for a redo is no new action. None is no press.
    pub(in crate::workspace) fn pressed_again(&mut self, presses: &[Pressed<'_>], now: Instant) {
        if presses.is_empty() {
            return;
        }
        self.presses.push(group_of(presses));
        self.until = Some(now + KEYS_FOR);
    }

    /// The press of Archive that a Command-Z at `now` takes back: the newest, with the sessions it put away and how each stood before. None when the seven
    /// seconds are over or no press is left, which is a Command-Z for someone else. Taking one back begins the seven seconds again for the rest.
    pub(in crate::workspace) fn take_back(&mut self, now: Instant) -> Option<Group> {
        self.forget_if_over(now);
        let press = self.presses.pop()?;
        self.until = Some(now + KEYS_FOR);
        Some(press)
    }

    /// The Command-Z that took the press `group` back put its sessions in the list again (`take_back` gave it, and the window did what it says for the sessions that were still away): it is
    /// the step that Shift-Command-Z puts away again.
    pub(in crate::workspace) fn took_back(&mut self, group: Group) {
        if !group.is_empty() {
            self.undone.push(group);
        }
    }

    /// The Undo of a line took back the press of this session that stood as `before`, at `now`: the key has nothing to take back for it, or it would put the
    /// session where the button had put it already and a Command-Z would be spent on that. An undo is an undo, so Shift-Command-Z puts it away again.
    pub(in crate::workspace) fn taken_by_the_button(&mut self, press: Pressed<'_>, now: Instant) {
        self.taken_together_by_the_button(&[press], now);
    }

    /// The Undo of the line of a press that put several sessions away took the whole press back: the same, for the group.
    pub(in crate::workspace) fn taken_together_by_the_button(&mut self, presses: &[Pressed<'_>], now: Instant) {
        let group = group_of(presses);
        if let Some(at) = self.presses.iter().rposition(|kept| *kept == group) {
            let taken = self.presses.remove(at);
            self.undone.push(taken);
            self.until = Some(now + KEYS_FOR);
        }
    }

    /// The press that a Shift-Command-Z at `now` puts away again: the one that an undo took back last, with the sessions it had put away and how each stood before it (that is how each stands
    /// now, unless something was done to it since). None when the seven seconds are over or nothing was taken back since the last press of Archive, which is a Shift-Command-Z for someone else.
    /// The seven seconds begin again for what is still to be put away.
    pub(in crate::workspace) fn forward(&mut self, now: Instant) -> Option<Group> {
        self.forget_if_over(now);
        let press = self.undone.pop()?;
        self.until = Some(now + KEYS_FOR);
        Some(press)
    }

    /// Whether a Shift-Command-Z at `now` has an undo to put away again: what the palette's row `Redo` is listed by.
    pub(in crate::workspace) fn can_redo(&self, now: Instant) -> bool {
        !self.undone.is_empty() && self.until.is_some_and(|until| now < until)
    }

    /// Whether a Command-Z at `now` has an archive to take back (what the tests of the rule ask).
    #[cfg(test)]
    pub(in crate::workspace) fn waits(&self, now: Instant) -> bool {
        !self.presses.is_empty() && self.until.is_some_and(|until| now < until)
    }

    /// The seven seconds are over: what is kept is let go of, so that the list does not grow with a long run.
    fn forget_if_over(&mut self, now: Instant) {
        if self.until.is_some_and(|until| now >= until) {
            self.presses.clear();
            self.undone.clear();
            self.until = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::workspace::card::session_marks::{Edit, Marks};

    fn marks_after(marks: &mut Marks, key: &str) -> Archiving {
        let before = marks.archiving(key);
        marks.apply(key, &Edit::Archive(true), 1_000);
        before
    }

    /// The keys of the sessions of a group taken back, in the order the group holds them.
    fn keys_of(group: Option<Group>) -> Vec<String> {
        group.map(|group| group.into_iter().map(|(key, _)| key).collect()).unwrap_or_default()
    }

    #[test]
    fn the_key_takes_back_an_archive_for_seven_seconds_and_not_a_moment_longer() {
        let start = Instant::now();
        let mut marks = Marks::default();
        let mut history = History::default();
        let before = marks_after(&mut marks, "claude:a");
        history.pressed(Pressed { key: "claude:a", before }, start);

        assert_eq!(KEYS_FOR, Duration::from_secs(7), "the window of the key is seven seconds");
        assert!(history.waits(start + Duration::from_millis(6_999)), "just inside the seven seconds");
        assert!(!history.waits(start + KEYS_FOR), "at seven seconds the key is the panes' again");
        assert_eq!(history.take_back(start + KEYS_FOR), None, "a Command-Z that comes then takes nothing back");
        assert!(!history.waits(start), "and what was kept is let go of: nothing is left of it");

        let mut history = History::default();
        history.pressed(Pressed { key: "claude:a", before }, start);
        // b3703: a press is a group now, and a press of the button of a row is a group of one.
        assert_eq!(history.take_back(start + Duration::from_millis(6_999)), Some(vec![("claude:a".to_string(), before)]), "inside the seven seconds it is taken back");
        assert_eq!(history.take_back(start + Duration::from_millis(7_000)), None, "once, and not again");
    }

    #[test]
    fn archives_in_a_row_are_taken_back_newest_first_and_each_takes_the_seven_seconds_again() {
        let start = Instant::now();
        let mut marks = Marks::default();
        let mut history = History::default();
        for (at, key) in ["claude:a", "claude:b", "claude:c"].into_iter().enumerate() {
            let before = marks_after(&mut marks, key);
            history.pressed(Pressed { key, before }, start + Duration::from_secs(at as u64));
        }
        // The last press was at 2 s, so the key stands until 9 s. The first Command-Z, at 8.5 s, takes back the newest and the seven seconds begin again
        // from it: the others are there until 15.5 s although the first press is 15 s old by then.
        let first = history.take_back(start + Duration::from_millis(8_500));
        assert_eq!(keys_of(first), ["claude:c"], "the newest first");
        let second = history.take_back(start + Duration::from_millis(15_000));
        assert_eq!(keys_of(second), ["claude:b"], "six and a half seconds after the one before it");
        assert!(history.waits(start + Duration::from_millis(21_000)));
        assert!(!history.waits(start + Duration::from_millis(22_000)), "seven seconds after the second Command-Z the first press is let go of");
        assert_eq!(keys_of(history.take_back(start + Duration::from_millis(21_500))), ["claude:a"]);
        assert_eq!(history.take_back(start + Duration::from_millis(21_500)), None, "all three are back");
    }

    #[test]
    fn what_the_button_of_the_line_took_back_is_not_taken_back_again_by_the_key() {
        let start = Instant::now();
        let mut marks = Marks::default();
        let mut history = History::default();
        let a = marks_after(&mut marks, "claude:a");
        history.pressed(Pressed { key: "claude:a", before: a }, start);
        let b = marks_after(&mut marks, "claude:b");
        history.pressed(Pressed { key: "claude:b", before: b }, start + Duration::from_secs(1));

        history.taken_by_the_button(Pressed { key: "claude:b", before: b }, start + Duration::from_millis(1_500));
        assert_eq!(keys_of(history.take_back(start + Duration::from_secs(2))), ["claude:a"], "the key goes on to the press before it");
        // A button that is pressed for a session that was never kept changes nothing.
        history.taken_by_the_button(Pressed { key: "claude:zzz", before: Archiving::default() }, start + Duration::from_secs(2));
        assert!(!history.waits(start + Duration::from_secs(3)), "nothing is left");
    }

    #[test]
    fn a_new_press_after_the_seven_seconds_starts_a_history_of_its_own() {
        let start = Instant::now();
        let mut marks = Marks::default();
        let mut history = History::default();
        let a = marks_after(&mut marks, "claude:a");
        history.pressed(Pressed { key: "claude:a", before: a }, start);
        let b = marks_after(&mut marks, "claude:b");
        history.pressed(Pressed { key: "claude:b", before: b }, start + Duration::from_secs(30));
        assert_eq!(keys_of(history.take_back(start + Duration::from_secs(31))), ["claude:b"]);
        assert_eq!(history.take_back(start + Duration::from_secs(32)), None, "the press of half a minute ago is not kept");
    }

    #[test]
    fn a_press_that_put_several_away_is_one_entry_that_the_key_and_the_button_take_back_whole() {
        let start = Instant::now();
        let mut marks = Marks::default();
        let mut history = History::default();
        let single = marks_after(&mut marks, "claude:solo");
        history.pressed(Pressed { key: "claude:solo", before: single }, start);
        let run: Vec<(&str, Archiving)> = ["claude:a", "claude:b", "claude:c"].into_iter().map(|key| (key, marks_after(&mut marks, key))).collect();
        let pressed: Vec<Pressed<'_>> = run.iter().map(|(key, before)| Pressed { key, before: *before }).collect();
        history.pressed_together(&pressed, start + Duration::from_secs(1));
        history.pressed_together(&[], start + Duration::from_secs(2));

        // A run of none is no press, and the run is the newest entry: one Command-Z gives all three, in the order the run was put away in.
        assert_eq!(keys_of(history.take_back(start + Duration::from_secs(3))), ["claude:a", "claude:b", "claude:c"]);
        assert_eq!(keys_of(history.take_back(start + Duration::from_secs(4))), ["claude:solo"], "and the next is the press before it");

        // The Undo of the line of a run takes the whole entry out, so the key has nothing to take back for it.
        let mut history = History::default();
        history.pressed(Pressed { key: "claude:solo", before: single }, start);
        history.pressed_together(&pressed, start + Duration::from_secs(1));
        history.taken_together_by_the_button(&pressed, start + Duration::from_millis(1_500));
        assert_eq!(keys_of(history.take_back(start + Duration::from_secs(2))), ["claude:solo"]);
        assert!(!history.waits(start + Duration::from_secs(3)));
    }
}
