//! What a program says of how far it has got: `ESC ] 9 ; 4 ; state ; percent`, which ConEmu began and Windows Terminal, Ghostty and the
//! programs that talk to them (`cargo`, `winget`, an agent at work) say. It is no message for the person (`osc::iterm` still gives none for
//! it): it is one more thing a pane shows, as a thin bar along the foot of its head and as a percent where its tab says how it stands.
//!
//! This file is the facts and the rules and no picture of them: what the command means (`parse`), what a pane keeps of it (`Held`: the last
//! word, taken away by a remove, by the end of the program and by thirty seconds without a word) and where the bar lies along the head
//! (`span`). The window hears it in the output it already reads (`osc::Scanner`, `session::Sink::feed`), as it hears a notification, so
//! no message between the server and a window carries it: an old window with a new server and a new window with an old one read the same
//! bytes, and a computer across the network is read the same way. The picture is `progress_bar.rs`.

use std::time::{Duration, Instant};

/// How a program says it stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    /// `0`: it takes its progress away.
    Remove,
    /// `1`: it goes on, `percent` of the way.
    Normal,
    /// `2`: it failed (the percent, where it says one, is how far it got).
    Error,
    /// `3`: it works and cannot say how far.
    Indeterminate,
    /// `4`: it is held up, and waits.
    Paused,
}

/// What a program said: how it stands and, where it said a number, how far (0 to 100).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Progress {
    pub state: State,
    pub percent: Option<u8>,
}

/// What follows `9;` in an `OSC 9`: `4;state;percent`. `None` when it is not that, or says nothing that can be used: a state that is no
/// state, a number that is no number, and a normal bar with no number (it has nowhere to stand). A number that is out of 0 to 100 is the
/// nearest end, and what follows it is not read; an error or a pause that says none keeps where the bar was (`Held::hear`).
pub fn parse(rest: &str) -> Option<Progress> {
    let mut parts = rest.split(';');
    if parts.next()? != "4" {
        return None;
    }
    let state = match parts.next()?.trim() {
        "0" => State::Remove,
        "1" => State::Normal,
        "2" => State::Error,
        "3" => State::Indeterminate,
        "4" => State::Paused,
        _ => return None,
    };
    let said = parts.next().map(str::trim).filter(|said| !said.is_empty());
    let percent = match (state, said) {
        // These two have no use for a number, whatever follows.
        (State::Remove | State::Indeterminate, _) => None,
        (State::Normal, None) => return None,
        (_, None) => None,
        (_, Some(said)) => Some(percent_of(said)?),
    };
    Some(Progress { state, percent })
}

/// A whole number of any size or sign, as a percent: past an end of 0 to 100 it is that end. `None` for what is no whole number.
fn percent_of(text: &str) -> Option<u8> {
    let (negative, digits) = match text.strip_prefix('-') {
        Some(digits) => (true, digits),
        None => (false, text.strip_prefix('+').unwrap_or(text)),
    };
    if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    if negative {
        return Some(0);
    }
    // A long run of digits is a big number and not a mistake: it stops at 100 while it is read, so that it cannot overflow.
    Some(digits.bytes().fold(0u32, |sum, byte| (sum * 10 + u32::from(byte - b'0')).min(100)) as u8)
}

/// How long a pane believes a program that does not say it again. A program that was killed leaves its bar standing, and nobody takes it
/// away, so what is held is let go of after this; one that is alive and goes on says it again well before.
pub const STALE: Duration = Duration::from_secs(30);

/// What a pane shows of a program's progress at one moment: how it stands (never `Remove`, which shows nothing) and how far.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shown {
    pub state: State,
    pub percent: u8,
}

impl Shown {
    /// The number a row says beside how its tab stands: none while the program cannot tell how far.
    pub fn number(self) -> Option<u8> {
        (self.state != State::Indeterminate).then_some(self.percent)
    }
}

/// What was said and when.
#[derive(Clone, Copy, Debug)]
struct Said {
    shown: Shown,
    /// Since when it has stood in this state: the bar that goes round goes round from here, and a program that says it again every
    /// second does not begin it again every second.
    began: Instant,
    /// When the program last said it.
    at: Instant,
}

/// The last thing a pane's program said of its progress, until it is taken away, the program ends or `STALE` has passed. A program that
/// never says it leaves this empty, and nothing anywhere shows it.
#[derive(Clone, Copy, Debug, Default)]
pub struct Held {
    last: Option<Said>,
}

impl Held {
    /// What the program said at `now`. Whether what is shown is another than before: the caller draws again only then, and a program that
    /// says the same thing ten times a second (as a build does) costs the window nothing.
    pub fn hear(&mut self, said: Progress, now: Instant) -> bool {
        let before = self.last.map(|last| last.shown);
        self.last = match said.state {
            State::Remove => None,
            state => {
                // A number that is not said is the one before; a program that goes round has none.
                let percent = match (state, said.percent) {
                    (State::Indeterminate, _) => 0,
                    (_, Some(percent)) => percent,
                    (_, None) => before.map_or(0, |shown| shown.percent),
                };
                let shown = Shown { state, percent };
                let began = match self.last {
                    Some(last) if last.shown.state == state => last.began,
                    _ => now,
                };
                Some(Said { shown, began, at: now })
            }
        };
        before != self.last.map(|last| last.shown)
    }

    /// Takes what is held away, as the end of the program does. Whether there was something.
    pub fn clear(&mut self) -> bool {
        self.last.take().is_some()
    }

    /// Whether anything is held, believed or not.
    #[cfg(any(test, test_support))]
    pub fn is_empty(&self) -> bool {
        self.last.is_none()
    }

    /// What the pane shows at `now` and for how long it has been in this state: nothing for a program that has been silent for `STALE`.
    pub fn look(&self, now: Instant) -> Option<(Shown, Duration)> {
        let last = self.last.filter(|last| now.saturating_duration_since(last.at) < STALE)?;
        Some((last.shown, now.saturating_duration_since(last.began)))
    }

    /// How long until the pane has to look again though the program says nothing: when what it holds goes stale and, for the bar that goes
    /// round and is moved (`moving`), at its next step. None while nothing is held.
    pub fn wake_in(&self, now: Instant, moving: bool) -> Option<Duration> {
        let last = self.last?;
        let stale = (last.at + STALE).saturating_duration_since(now);
        if last.shown.state != State::Indeterminate || !moving {
            return Some(stale);
        }
        let into = now.saturating_duration_since(last.began).as_millis() % STEP.as_millis();
        Some(stale.min(STEP - Duration::from_millis(into as u64)))
    }
}

/// How thick the bar is, in points.
pub const THICK: f32 = 2.0;

/// The bar that goes round: seven steps in 1.4 seconds, each one a place of a short segment along the head.
pub const STEPS: u32 = 7;
pub const STEP: Duration = Duration::from_millis(200);

/// How long the segment is, of the head's width.
pub const SEGMENT: f32 = 0.25;

/// Which of its seven places the bar that goes round stands in, `elapsed` after it began: 0 to 6, and then 0 again.
pub fn step_at(elapsed: Duration) -> u32 {
    ((elapsed.as_millis() / STEP.as_millis()) % u128::from(STEPS)) as u32
}

/// Where the bar lies along the head, in parts of its width: where it begins and how long it is. A bar with a number lies from the start
/// as far as the number says; the one that goes round is a segment that steps from the start to the end in `STEPS` places (`step`).
pub fn span(shown: Shown, step: u32) -> (f32, f32) {
    match shown.state {
        State::Indeterminate => {
            let last = (STEPS - 1) as f32;
            (step.min(STEPS - 1) as f32 / last * (1.0 - SEGMENT), SEGMENT)
        }
        _ => (0.0, f32::from(shown.percent.min(100)) / 100.0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(state: State, percent: Option<u8>) -> Progress {
        Progress { state, percent }
    }

    #[test]
    fn every_state_of_the_command_is_read() {
        let table = [
            ("4;0", State::Remove, None),
            ("4;0;0", State::Remove, None),
            ("4;0;77", State::Remove, None),
            ("4;1;0", State::Normal, Some(0)),
            ("4;1;50", State::Normal, Some(50)),
            ("4;1;100", State::Normal, Some(100)),
            ("4;2;30", State::Error, Some(30)),
            ("4;2", State::Error, None),
            ("4;2;", State::Error, None),
            ("4;3", State::Indeterminate, None),
            ("4;3;55", State::Indeterminate, None),
            ("4;4;12", State::Paused, Some(12)),
            ("4;4", State::Paused, None),
            // Blanks round a number are not part of it, and what follows it is not read.
            ("4;1; 9 ", State::Normal, Some(9)),
            ("4;1;5;6", State::Normal, Some(5)),
        ];
        for (rest, state, percent) in table {
            assert_eq!(parse(rest), Some(said(state, percent)), "{rest:?}");
        }
    }

    #[test]
    fn the_percent_is_kept_inside_0_to_100() {
        for (rest, percent) in [
            ("4;1;101", 100),
            ("4;1;150", 100),
            ("4;1;255", 100),
            ("4;1;256", 100),
            ("4;1;99999999999999999999999999", 100),
            ("4;1;-5", 0),
            ("4;1;-99999999999999999999", 0),
            ("4;1;+7", 7),
            ("4;1;007", 7),
            ("4;2;1000", 100),
            ("4;4;-1", 0),
        ] {
            assert_eq!(parse(rest).and_then(|said| said.percent), Some(percent), "{rest}");
        }
    }

    #[test]
    fn a_state_or_a_number_that_is_none_says_nothing() {
        for rest in [
            "", "4", "4;", "4;x", "4;5", "4;9", "4;-1", "4;00", "4;1", "4;1;", "4;1;x", "4;1;5x", "4;1;5.5", "4;2;x", "4;4;1e1", "5;1;50", "40;1;50",
            "9;4;1;50", " 4;1;50", "4;1;--5", "4;1;+", "4;1;-",
        ] {
            assert_eq!(parse(rest), None, "{rest:?}");
        }
    }

    #[test]
    fn what_a_program_says_is_kept_as_the_last_word_and_a_remove_takes_it_away() {
        let t0 = Instant::now();
        let mut held = Held::default();
        assert!(held.is_empty() && held.look(t0).is_none(), "a program that says nothing shows nothing");
        assert!(!held.hear(said(State::Remove, None), t0), "a remove of nothing is not news");
        assert!(held.hear(said(State::Normal, Some(40)), t0));
        assert_eq!(held.look(t0).map(|(shown, _)| shown), Some(Shown { state: State::Normal, percent: 40 }));
        assert!(!held.hear(said(State::Normal, Some(40)), t0 + Duration::from_millis(100)), "the same word again is no news");
        assert!(held.hear(said(State::Normal, Some(41)), t0 + Duration::from_millis(200)));
        assert!(held.hear(said(State::Remove, Some(41)), t0 + Duration::from_millis(300)), "a remove is news when there was a bar");
        assert!(held.is_empty() && held.look(t0 + Duration::from_millis(300)).is_none());
    }

    #[test]
    fn an_error_or_a_pause_that_says_no_number_keeps_how_far_the_bar_was() {
        let t0 = Instant::now();
        let mut held = Held::default();
        held.hear(said(State::Normal, Some(63)), t0);
        assert!(held.hear(said(State::Error, None), t0));
        assert_eq!(held.look(t0).map(|(shown, _)| shown), Some(Shown { state: State::Error, percent: 63 }));
        held.hear(said(State::Paused, None), t0);
        assert_eq!(held.look(t0).map(|(shown, _)| shown), Some(Shown { state: State::Paused, percent: 63 }));
        held.hear(said(State::Paused, Some(70)), t0);
        assert_eq!(held.look(t0).map(|(shown, _)| shown), Some(Shown { state: State::Paused, percent: 70 }));
        // A bar that goes round has no number to keep, and says none.
        held.hear(said(State::Indeterminate, None), t0);
        let (shown, _) = held.look(t0).unwrap();
        assert_eq!((shown.state, shown.number()), (State::Indeterminate, None));
        assert_eq!(Shown { state: State::Error, percent: 63 }.number(), Some(63));
    }

    #[test]
    fn what_a_program_leaves_standing_is_let_go_of_after_thirty_seconds_without_a_word() {
        let t0 = Instant::now();
        let at = |seconds: f32| t0 + Duration::from_secs_f32(seconds);
        let mut held = Held::default();
        held.hear(said(State::Normal, Some(40)), t0);
        assert!(held.look(at(0.0)).is_some());
        assert!(held.look(at(29.9)).is_some(), "29.9 seconds is not thirty");
        assert!(held.look(at(30.0)).is_none(), "at thirty seconds a program that has not said it again has no bar");
        assert!(!held.is_empty(), "it is let go of by looking, and taken away by whoever tidies (`clear`)");
        // Saying the same again, though it is no news, begins the thirty seconds again.
        assert!(!held.hear(said(State::Normal, Some(40)), at(20.0)));
        assert!(held.look(at(49.9)).is_some());
        assert!(held.look(at(50.0)).is_none());
        // A clock that went back (a stepped one) is not a reason to forget a bar.
        assert!(held.look(t0).is_some());
        assert!(held.clear());
        assert!(!held.clear(), "nothing to take away twice");
    }

    #[test]
    fn the_pane_is_told_to_look_again_when_the_bar_goes_stale_and_at_each_step_of_the_one_that_goes_round() {
        let t0 = Instant::now();
        let mut held = Held::default();
        assert_eq!(held.wake_in(t0, true), None, "nothing held, nothing to wait for");
        held.hear(said(State::Normal, Some(10)), t0);
        assert_eq!(held.wake_in(t0, true), Some(STALE));
        assert_eq!(held.wake_in(t0 + Duration::from_secs(12), true), Some(Duration::from_secs(18)));
        assert_eq!(held.wake_in(t0 + Duration::from_secs(31), true), Some(Duration::ZERO));
        held.hear(said(State::Indeterminate, None), t0);
        assert_eq!(held.wake_in(t0, true), Some(STEP));
        assert_eq!(held.wake_in(t0 + Duration::from_millis(50), true), Some(Duration::from_millis(150)));
        assert_eq!(held.wake_in(t0 + Duration::from_millis(200), true), Some(STEP));
        assert_eq!(held.wake_in(t0 + Duration::from_secs(29) + Duration::from_millis(950), true), Some(Duration::from_millis(50)));
        assert_eq!(held.wake_in(t0 + Duration::from_millis(50), false), Some(STALE - Duration::from_millis(50)), "where nothing moves only the end is waited for");
    }

    #[test]
    fn the_bar_that_goes_round_steps_seven_places_in_a_second_and_four_tenths_and_begins_again() {
        let ms = Duration::from_millis;
        let table = [(0, 0), (199, 0), (200, 1), (399, 1), (400, 2), (1000, 5), (1199, 5), (1200, 6), (1399, 6), (1400, 0), (2800, 0), (2999, 0), (3000, 1)];
        for (elapsed, step) in table {
            assert_eq!(step_at(ms(elapsed)), step, "{elapsed} ms");
        }
        assert_eq!(STEP * STEPS, Duration::from_millis(1400), "seven steps are the whole turn");
        let round = Shown { state: State::Indeterminate, percent: 0 };
        // The segment stands at the start, then at the end, with the same length, and is whole inside the head at each place.
        assert_eq!(span(round, 0), (0.0, SEGMENT));
        let (from, length) = span(round, 6);
        assert!((from + length - 1.0).abs() < 1e-6 && length == SEGMENT, "{from} {length}");
        let mut last = -1.0;
        for step in 0..STEPS {
            let (from, length) = span(round, step);
            assert!(from > last && from >= 0.0 && from + length <= 1.0 + 1e-6, "step {step}: {from} {length}");
            last = from;
        }
        assert_eq!(span(round, 99), span(round, 6), "a step that is not one is the last");
    }

    #[test]
    fn a_bar_with_a_number_lies_from_the_start_as_far_as_the_number_says() {
        for (percent, length) in [(0, 0.0), (1, 0.01), (50, 0.5), (100, 1.0)] {
            for state in [State::Normal, State::Error, State::Paused] {
                assert_eq!(span(Shown { state, percent }, 3), (0.0, length), "{state:?} {percent}");
            }
        }
        assert_eq!(span(Shown { state: State::Normal, percent: 250 }, 0), (0.0, 1.0), "a number that was never kept is not drawn past the end");
    }

    #[test]
    fn a_bar_that_goes_round_begins_when_its_state_does_and_not_each_time_it_is_said_again() {
        let t0 = Instant::now();
        let mut held = Held::default();
        held.hear(said(State::Indeterminate, None), t0);
        held.hear(said(State::Indeterminate, None), t0 + Duration::from_millis(900));
        let (_, since) = held.look(t0 + Duration::from_millis(1000)).unwrap();
        assert_eq!(since, Duration::from_millis(1000), "said again, it does not go back to its first step");
        held.hear(said(State::Normal, Some(5)), t0 + Duration::from_millis(1100));
        held.hear(said(State::Indeterminate, None), t0 + Duration::from_millis(1200));
        let (_, since) = held.look(t0 + Duration::from_millis(1300)).unwrap();
        assert_eq!(since, Duration::from_millis(100), "another state between begins it anew");
    }
}
