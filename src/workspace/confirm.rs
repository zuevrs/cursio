//! "Press again to confirm": the one answer that the window takes for a question that is asked by the same press. Throwing
//! a file's edits away, closing a pinned tab, closing the tabs of a project, breaking off an agent's turn and closing a card
//! of the overview all ask once and go on at the second press. A double click, or a key that is held down, is a second press
//! a few tens of milliseconds after the first, and it must not be taken for the answer of a question that nobody has read.

use std::time::{Duration, Instant};

/// How long after the question was asked a press is taken for its answer: the time to read it. A double click and a key
/// that repeats arrive sooner than this. Every question that the same press answers reads this one value and keeps no copy
/// (a copy that drifts would give a person more time to read one question than another): the window's own (`Confirm`),
/// the card that asks before an update restarts (`update_window::leave_step`) and Quit's question of the quick terminal's
/// shell (`shell/quick_terminal.rs`).
pub(crate) const READ_FOR: Duration = Duration::from_millis(600);

/// How long a question waits for its answer: after this the same press asks again. The words that ask it stay as long
/// (`Workspace::put_question`, and the ask of the switch of a pane that is at work), or a press would answer a question that
/// is no longer on the screen.
pub(crate) const KEPT_FOR: Duration = Duration::from_secs(6);

/// A press that follows the one before it (answered or not) by less than this is part of the same gesture. A key that is
/// bound to an action reaches the window as the action alone, without the key event and its `is_held`, so a held key is
/// told by its rhythm: each of its repeats comes a few tens of milliseconds after the last and keeps the gesture going, and
/// the answer is a press that comes after a quiet moment.
const SAME_GESTURE: Duration = Duration::from_millis(300);

/// A press of a KEY (`Confirm::key_repeats`) that follows the one before it by less than this is a repeat of it, and a held key arrives as one press after another: the first repeat
/// after the system's pause (about 0.4 s as it comes, longer where a person set it so) and the rest every few tens of milliseconds. A press that comes after a quiet moment is a press
/// of its own. A pause set to more than this makes the first repeat a press of its own, as it would be for a hand; the repeats after it are repeats.
const KEY_CHAIN: Duration = Duration::from_millis(700);

/// What was asked, of what, and when; and when the last press came.
pub(super) struct Confirm<K> {
    asked: Option<(K, Instant)>,
    last: Option<Instant>,
    /// When the last press of the key that this question is pressed by came (`key_repeats`): the rhythm of a held key, which no question closes.
    key_last: Option<Instant>,
}

impl<K> Default for Confirm<K> {
    fn default() -> Self {
        Confirm { asked: None, last: None, key_last: None }
    }
}

impl<K: PartialEq> Confirm<K> {
    /// A press that asks for `key`. True when it is the answer to a question that was asked of the same thing, that has been
    /// open for at least `READ_FOR` and for less than `KEPT_FOR`, and the press is not part of a double click or of a key that
    /// is held (`repeated`: `ClickEvent::click_count() > 1`, `KeyDownEvent::is_held`). Any other press asks the question
    /// (and says no), and a press that is refused leaves the question as it was.
    pub(super) fn press(&mut self, key: K, now: Instant, repeated: bool) -> bool {
        let gesture = self.last.is_some_and(|last| now.saturating_duration_since(last) < SAME_GESTURE);
        self.last = Some(now);
        let open = match &self.asked {
            Some((asked, at)) if *asked == key => Some(now.saturating_duration_since(*at)).filter(|age| *age < KEPT_FOR),
            _ => None,
        };
        match open {
            Some(age) if !repeated && !gesture && age >= READ_FOR => {
                self.asked = None;
                true
            }
            Some(_) => false,
            None => {
                self.asked = Some((key, now));
                false
            }
        }
    }

    /// A press of the key at `now`, told as the first of a gesture or a repeat of the one before it (`KEY_CHAIN`): a key that is bound to an action reaches the window as the action alone
    /// (`SAME_GESTURE`), so a held key is told by its rhythm. True for a repeat: the press does nothing, as a double click's second click does nothing. The rhythm is the key's, and
    /// neither `press` nor `forget` touches it.
    pub(super) fn key_repeats(&mut self, now: Instant) -> bool {
        let repeat = self.key_last.is_some_and(|last| now.saturating_duration_since(last) < KEY_CHAIN);
        self.key_last = Some(now);
        repeat
    }

    /// What is being asked, for what shows it (the button that says "yes").
    pub(super) fn asked(&self) -> Option<&K> {
        self.asked.as_ref().map(|(key, _)| key)
    }

    /// Lets the question go when it has waited longer than it is kept. True when it did.
    pub(super) fn expire(&mut self, now: Instant) -> bool {
        match &self.asked {
            Some((_, at)) if now.saturating_duration_since(*at) >= KEPT_FOR => {
                self.asked = None;
                true
            }
            _ => false,
        }
    }

    /// Nothing is asked any more: the next press asks.
    pub(super) fn forget(&mut self) {
        self.asked = None;
    }

    #[cfg(all(test, feature = "offscreen"))]
    pub(super) fn age_for_test(&mut self, by: Duration) {
        if let Some((_, at)) = &mut self.asked {
            *at -= by;
        }
        if let Some(last) = &mut self.last {
            *last -= by;
        }
        if let Some(last) = &mut self.key_last {
            *last -= by;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(start: Instant, millis: u64) -> Instant {
        start + Duration::from_millis(millis)
    }

    #[test]
    fn the_first_press_asks_and_a_press_after_the_pause_answers() {
        let t = Instant::now();
        let mut ask = Confirm::default();
        assert!(!ask.press("a", at(t, 0), false), "the first press is the question");
        assert_eq!(ask.asked(), Some(&"a"));
        assert!(ask.press("a", at(t, 700), false), "the second, after the pause, is the answer");
        assert_eq!(ask.asked(), None, "and it is answered once");
        assert!(!ask.press("a", at(t, 1400), false), "the next press asks again");
    }

    #[test]
    fn a_second_press_inside_the_pause_is_not_the_answer_and_the_question_stays() {
        let t = Instant::now();
        let mut ask = Confirm::default();
        assert!(!ask.press(1_u64, at(t, 0), false));
        assert!(!ask.press(1, at(t, 40), false), "a double click's second click, as a few tens of ms later");
        assert!(!ask.press(1, at(t, 599), false), "not before it has had time to be read");
        assert_eq!(ask.asked(), Some(&1), "the question is still open");
        // The person read it, and pressed once more.
        assert!(ask.press(1, at(t, 1500), false));
    }

    #[test]
    fn a_double_click_is_not_the_answer_whatever_time_has_passed() {
        let t = Instant::now();
        let mut ask = Confirm::default();
        assert!(!ask.press("file", at(t, 0), false));
        // The second click of a double click that was made on the answer, a second later: it says it is the second of two.
        assert!(!ask.press("file", at(t, 1000), true));
        assert_eq!(ask.asked(), Some(&"file"), "it was refused, the question stays");
        assert!(ask.press("file", at(t, 2000), false), "a single click later is the answer");
    }

    #[test]
    fn a_key_that_is_held_never_answers_while_it_is_held_and_a_new_press_does() {
        let t = Instant::now();
        let mut ask = Confirm::default();
        assert!(!ask.press("tab", at(t, 0), false));
        // A key repeats every 90 ms from the first press on: past the pause, and still not the answer.
        let mut answered = false;
        for step in 1..=30 {
            answered |= ask.press("tab", at(t, step * 90), false);
        }
        assert!(!answered, "no repeat is taken for the answer, though the held key passed the pause");
        assert_eq!(ask.asked(), Some(&"tab"));
        // Let go, and press again after a quiet moment.
        assert!(ask.press("tab", at(t, 30 * 90 + 500), false));
        // The key event says it is held where the platform tells it.
        assert!(!ask.press("tab", at(t, 10_000), false));
        assert!(!ask.press("tab", at(t, 11_000), true));
    }

    #[test]
    fn a_key_that_is_held_is_one_press_and_the_press_after_a_quiet_moment_is_another() {
        let t = Instant::now();
        let mut ask: Confirm<u8> = Confirm::default();
        assert!(!ask.key_repeats(at(t, 0)), "the first press is a press of its own");
        // The system's pause, then a repeat every 90 ms for three seconds.
        assert!(ask.key_repeats(at(t, 400)), "the first repeat, after the pause");
        for step in 1..=30 {
            assert!(ask.key_repeats(at(t, 400 + step * 90)), "repeat {step}");
        }
        // Let go. A press a second after the last repeat is a press of its own, and the next one close behind it is its repeat.
        let last = 400 + 30 * 90;
        assert!(!ask.key_repeats(at(t, last + 1_000)));
        assert!(ask.key_repeats(at(t, last + 1_100)));
        // The question that the key asks, and its being let go of, are the key's rhythm no more than the rhythm is theirs.
        ask.press(1, at(t, last + 1_200), false);
        ask.forget();
        assert!(ask.key_repeats(at(t, last + 1_300)));
        assert!(!ask.key_repeats(at(t, last + 3_000)), "and the quiet moment ends it");
    }

    #[test]
    fn a_question_is_forgotten_after_six_seconds_and_the_press_asks_it_again() {
        let t = Instant::now();
        let mut ask = Confirm::default();
        assert!(!ask.press("x", at(t, 0), false));
        assert!(!ask.expire(at(t, 5_999)));
        assert!(!ask.press("x", at(t, 6_000), false), "too late: this press is the question again");
        assert!(ask.press("x", at(t, 6_700), false));
        let mut ask = Confirm::default();
        assert!(!ask.press("x", at(t, 0), false));
        assert!(ask.expire(at(t, 6_000)), "left to itself, it lets go");
        assert_eq!(ask.asked(), None);
        assert!(!ask.expire(at(t, 7_000)), "once");
    }

    /// The window's questions and the card that asks before an update restarts wait the one pair of times, to the millisecond. Quit's question of the quick terminal's shell reads the same pair
    /// (`quit_ask_tests` in `shell/quick_terminal.rs`), and none of the three has a number of its own.
    #[test]
    fn the_questions_of_the_window_and_the_update_card_wait_the_same_two_times() {
        use crate::win_install::says::Language;
        use crate::workspace::update_window::{Leave, Phase, leave_step};
        let (t, ms) = (Instant::now(), Duration::from_millis(1));
        // Whether the press that comes `after` the question was asked answers it, for a question of the window.
        let window = |after: Duration| {
            let mut ask = Confirm::default();
            assert!(!ask.press("tab", t, false), "the first press asks");
            ask.press("tab", t + after, false)
        };
        // The same for the card's: the press that begins the restart while a program runs (`Leave::Go`), after the card asked.
        let card = |after: Duration| {
            let (ready, asked) = (Phase::Ready(Language::Same), Duration::from_secs(100));
            leave_step(Some(&ready), Some(asked), asked + after, true).0 == Leave::Go
        };
        for (said, after, answers) in [("a moment before the time to read it", READ_FOR - ms, false), ("at the time to read it", READ_FOR, true)] {
            assert_eq!(window(after), answers, "a question of the window, {said}");
            assert_eq!(card(after), answers, "the card of the update, {said}");
        }
        // The window's question is forgotten at the second time. The card's has none: the person may come back to it when he likes.
        assert!(window(KEPT_FOR - ms), "a moment before it is forgotten the press still answers it");
        assert!(!window(KEPT_FOR), "at that time it is gone and the press asks again");
        assert!(card(KEPT_FOR * 10), "the card keeps its question");
        let lets_go = |after: Duration| {
            let mut ask = Confirm::default();
            ask.press("tab", t, false);
            ask.expire(t + after)
        };
        assert!(!lets_go(KEPT_FOR - ms) && lets_go(KEPT_FOR), "left to itself, a question lets go at the same time");
    }

    #[test]
    fn a_press_on_another_thing_is_a_question_of_its_own_and_forget_closes_it() {
        let t = Instant::now();
        let mut ask = Confirm::default();
        assert!(!ask.press("a", at(t, 0), false));
        assert!(!ask.press("b", at(t, 1000), false), "a different thing: asked, not answered");
        assert_eq!(ask.asked(), Some(&"b"));
        assert!(!ask.press("a", at(t, 2000), false), "and the first question was dropped for it");
        ask.forget();
        assert_eq!(ask.asked(), None);
        assert!(!ask.press("a", at(t, 3000), false), "after forget the press asks");
    }
}
