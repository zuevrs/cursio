//! The tone in a Focus of the Mac (b2336, his A994): while a Focus is on and the person's switch says so, the tone is not played, it takes no place in the
//! gaps of the tones, and the first tone after the Focus is played as if nothing had been. A fake answer stands where the Mac's would be: whether a Focus is
//! on is for the person's Mac to say, and nothing here asks it.

use super::*;
use crate::config::grid::State;
use std::cell::{Cell, RefCell};

fn note(pane: u32, kind: Kind) -> Note {
    Note { machine: None, pane, kind, title: "Claude Code".to_string(), body: "it needs you".to_string(), anchor: None }
}

thread_local! {
    /// Whether a Focus is on for this test (each test has a thread of its own), and the tones the seam was asked to play.
    static FOCUS: Cell<bool> = const { Cell::new(false) };
    static HEARD: RefCell<Vec<State>> = const { RefCell::new(Vec::new()) };
}

fn focus_now() -> bool {
    FOCUS.with(Cell::get)
}

// The seam takes the volume too since `notifications.sound_volume` (b2025) and the sound and not the state since the sound of each state can be picked (b3507):
// these tests are about the Focus and do not read the volume, and they pick no sound, so a state is read back from its own.
fn hear(tone: crate::config::SoundTone, _volume: crate::config::SoundVolume) {
    let state = crate::config::grid::STATES.into_iter().find(|state| crate::config::SoundTone::default_of(*state) == tone).expect("the sound of one of the four states");
    HEARD.with(|heard| heard.borrow_mut().push(state));
}

fn heard() -> Vec<State> {
    HEARD.with(|heard| heard.borrow().clone())
}

fn notifier() -> Notifier {
    let mut notifier = Notifier::new(true);
    notifier.tone_seam = hear;
    notifier.focus_seam = focus_now;
    notifier
}

#[test]
fn a_tone_is_not_played_while_a_focus_is_on_and_is_when_it_is_not() {
    let mut notifier = notifier();
    FOCUS.with(|focus| focus.set(true));
    assert!(!notifier.tone(State::Needs, &note(1, Kind::Waiting)), "a Focus is on: no tone");
    assert!(heard().is_empty(), "and the player was not asked");
    assert_eq!((notifier.tones().0, notifier.muted()), (0, 1), "a tone that a Focus kept quiet is counted as that, and not as played");
    assert!(notifier.last().is_none(), "nothing was told");
    FOCUS.with(|focus| focus.set(false));
    assert!(notifier.tone(State::Needs, &note(1, Kind::Waiting)), "the Focus is over: the same ask is toned, as no gap was spent on the one before");
    assert_eq!(heard(), [State::Needs]);
    assert_eq!((notifier.tones().0, notifier.muted()), (1, 1));
}

#[test]
fn the_switch_off_plays_in_a_focus_too_and_the_mac_is_not_asked() {
    fn never() -> bool {
        panic!("a person who turned the mute off is not asked about a Focus: the Mac would ask them for it");
    }
    let mut notifier = notifier();
    notifier.focus_seam = never;
    notifier.set_focus_mute(false);
    assert!(notifier.tone(State::Done, &note(1, Kind::Finished)));
    assert_eq!(heard(), [State::Done]);
    assert_eq!(notifier.muted(), 0);
}

#[test]
fn a_tone_that_the_gaps_would_have_held_back_does_not_ask_about_a_focus() {
    fn asked() -> bool {
        FOCUS.with(|focus| focus.set(true));
        false
    }
    let mut notifier = notifier();
    assert!(notifier.tone(State::Needs, &note(1, Kind::Waiting)));
    notifier.focus_seam = asked;
    assert!(!notifier.tone(State::Needs, &note(1, Kind::Waiting)), "the same pane at once: held back by its gap");
    assert!(!FOCUS.with(Cell::get), "and the Mac was not asked about it: the first question of its kind is the person's, and is not wasted on a tone that would not have played");
}

#[test]
fn a_notifier_is_quiet_in_a_focus_by_default_and_a_script_or_a_test_never_has_one() {
    let notifier = Notifier::new(true);
    assert!(notifier.focus_mute, "the mute is on until the person turns it off");
    assert!(!(notifier.focus_seam)(), "a test or a scripted run has no Focus to ask about");
}
