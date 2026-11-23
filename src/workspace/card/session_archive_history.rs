//! The archives of the last seconds, kept so that Command-Z can take them back (b3724). The line that follows a press of Archive stays five seconds
//! (`notice::UNDO_LINE`); the key stays seven, counted from the press and counted again from each Command-Z that took one back, so that a person who
//! put three sessions away in a row takes them back one after the other. Past that the key is the panes' again: a Command-Z that no archive is
//! waiting for is let go on to whatever would have had it, and nothing here is kept longer than the seven seconds.
//!
//! The history is a plain list of the presses (the session and how it stood before the press) with the moment the key stops; it knows no window, so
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

/// The presses of Archive that the key can still take back, the newest last.
#[derive(Debug, Default)]
pub(in crate::workspace) struct History {
    presses: Vec<(String, Archiving)>,
    /// When the key stops taking them back: seven seconds after the last press of Archive or the last Command-Z that took one back.
    until: Option<Instant>,
}

impl History {
    /// A press of Archive at `now`. The seven seconds begin again, for this press and for the ones before it.
    pub(in crate::workspace) fn pressed(&mut self, press: Pressed<'_>, now: Instant) {
        self.forget_if_over(now);
        self.presses.push((press.key.to_string(), press.before));
        self.until = Some(now + KEYS_FOR);
    }

    /// The press of Archive that a Command-Z at `now` takes back: the newest, with the session's key and how it stood before. None when the seven
    /// seconds are over or no press is left, which is a Command-Z for someone else. Taking one back begins the seven seconds again for the rest.
    pub(in crate::workspace) fn take_back(&mut self, now: Instant) -> Option<(String, Archiving)> {
        self.forget_if_over(now);
        let press = self.presses.pop()?;
        self.until = Some(now + KEYS_FOR);
        Some(press)
    }

    /// The Undo of a line took back the press of this session that stood as `before`: the key has nothing to take back for it, or it would put the
    /// session where the button had put it already and a Command-Z would be spent on that.
    pub(in crate::workspace) fn taken_by_the_button(&mut self, press: Pressed<'_>) {
        if let Some(at) = self.presses.iter().rposition(|(key, before)| key == press.key && *before == press.before) {
            self.presses.remove(at);
        }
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
        assert_eq!(history.take_back(start + Duration::from_millis(6_999)), Some(("claude:a".to_string(), before)), "inside the seven seconds it is taken back");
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
        let first = history.take_back(start + Duration::from_millis(8_500)).expect("the newest");
        assert_eq!(first.0, "claude:c", "the newest first");
        let second = history.take_back(start + Duration::from_millis(15_000)).expect("six and a half seconds after the one before it");
        assert_eq!(second.0, "claude:b");
        assert!(history.waits(start + Duration::from_millis(21_000)));
        assert!(!history.waits(start + Duration::from_millis(22_000)), "seven seconds after the second Command-Z the first press is let go of");
        assert_eq!(history.take_back(start + Duration::from_millis(21_500)).map(|press| press.0), Some("claude:a".to_string()));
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

        history.taken_by_the_button(Pressed { key: "claude:b", before: b });
        assert_eq!(history.take_back(start + Duration::from_secs(2)).map(|press| press.0), Some("claude:a".to_string()), "the key goes on to the press before it");
        // A button that is pressed for a session that was never kept changes nothing.
        history.taken_by_the_button(Pressed { key: "claude:zzz", before: Archiving::default() });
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
        assert_eq!(history.take_back(start + Duration::from_secs(31)).map(|press| press.0), Some("claude:b".to_string()));
        assert_eq!(history.take_back(start + Duration::from_secs(32)), None, "the press of half a minute ago is not kept");
    }
}
