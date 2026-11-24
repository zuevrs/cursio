//! The tips of the quiet line under the field of the empty Thread (b3395) as plain facts: which of them have something to say, which one stands as time goes by and how much of it shows, and
//! the room that the line needs. What the tips say is the window's words and a test of them would be a copy of them; what is held here is that no tip names a command that the key map has
//! not got, that a tip whose command has no key is left out and one that has a key says it, that a change is a fade with the tip gone for a moment and never two at once, that no motion
//! keeps the first tip, and that a pane with no room for the line has none. Where the line stands and what a cross does is in `window_tests/tips_line.rs`.

use crate::chat_states::starters::Room;
use crate::chat_ui::tips::{Beat, FADE, HOLD, LINE, Tip, available, beat, fits, need};
use std::time::Duration;

#[test]
fn every_tip_that_names_a_key_names_a_command_that_the_key_map_has() {
    for tip in Tip::ALL {
        if let Some(command) = tip.command() {
            assert!(crate::keymap::table::row_of(command).is_some(), "{tip:?} names {command:?}, and the key map has no row of that name");
        }
    }
}

#[test]
fn a_tip_whose_command_has_no_key_is_left_out_and_the_others_stay_as_they_were_in_their_order() {
    let all = available(|_| Some("<keys>"));
    assert_eq!(all.len(), Tip::ALL.len(), "every tip has something to say where every command has a key: {all:?}");
    let palette = Tip::ALL.iter().position(|tip| *tip == Tip::Palette).expect("the palette is a tip");
    let without = available(|command| (command != "command-palette").then_some("<keys>"));
    let mut expected = all.clone();
    expected.remove(palette);
    assert_eq!(without, expected, "the tip of the palette is out and the rest is as it was");
    // Where no command has a key what is left is what names none.
    let none = available(|_| None);
    assert_eq!(none.len(), Tip::ALL.iter().filter(|tip| tip.command().is_none()).count());
    assert!(!none.is_empty(), "there are tips that need no key, so a person with no keys at all still has a line");
}

#[test]
fn a_tip_that_names_a_command_says_its_keys_and_one_that_names_none_does_not() {
    let said = available(|_| Some("<keys>"));
    for (tip, words) in Tip::ALL.iter().zip(&said) {
        assert_eq!(words.contains("<keys>"), tip.command().is_some(), "{tip:?}: {words}");
    }
}

#[test]
fn a_tip_stands_whole_for_its_hold_then_fades_out_and_the_next_fades_in() {
    assert_eq!(beat(Duration::ZERO, true), Beat { step: 0, shown: 1.0 });
    assert_eq!(beat(HOLD - Duration::from_millis(1), true), Beat { step: 0, shown: 1.0 }, "whole to the last moment of its hold");
    let leaving = beat(HOLD + FADE / 4, true);
    assert!(leaving.step == 0 && leaving.shown > 0.0 && leaving.shown < 1.0, "the tip is on its way out: {leaving:?}");
    assert_eq!(beat(HOLD + FADE / 2, true), Beat { step: 1, shown: 0.0 }, "gone for a moment, and the next is what comes");
    let coming = beat(HOLD + FADE * 3 / 4, true);
    assert!(coming.step == 1 && coming.shown > 0.0 && coming.shown < 1.0, "the next is on its way in: {coming:?}");
    assert_eq!(beat(HOLD + FADE, true), Beat { step: 1, shown: 1.0 }, "whole again");
    assert_eq!(beat((HOLD + FADE) * 7 + Duration::from_secs(1), true), Beat { step: 7, shown: 1.0 }, "a tip on for every hold that has gone by");
}

#[test]
fn a_change_is_never_two_tips_at_once_and_the_tip_changes_only_while_it_is_gone() {
    let period = (HOLD + FADE).as_millis() as u64;
    let (mut last, mut changes) = (beat(Duration::ZERO, true), 0);
    for ms in (0..=period * 3).step_by(10) {
        let now = beat(Duration::from_millis(ms), true);
        assert!((0.0..=1.0).contains(&now.shown), "{ms} ms: {now:?}");
        if now.step != last.step {
            changes += 1;
            assert_eq!(now.step, last.step + 1, "{ms} ms: one tip on at a time");
            assert!(last.shown < 0.1 && now.shown < 0.1, "{ms} ms: the tip changes while the line is gone: {last:?} then {now:?}");
        }
        last = now;
    }
    assert_eq!(changes, 3, "three periods, three changes");
}

#[test]
fn where_no_motion_is_wanted_the_first_tip_stays_whole_whatever_the_time() {
    for since in [Duration::ZERO, HOLD + FADE / 4, HOLD + FADE / 2, Duration::from_secs(86_400)] {
        assert_eq!(beat(since, false), Beat { step: 0, shown: 1.0 }, "{since:?}");
    }
}

#[test]
fn the_line_needs_its_own_height_and_the_air_round_it_and_a_pane_that_has_not_measured_yet_gives_it_its_room() {
    let room = |under: f32| Some(Room { under, line: 400.0 });
    assert!(need() > LINE, "what the line needs is more than the line: the point over it and the air under it");
    assert!(fits(None), "the first frame has measured nothing: the line is drawn, and the next frame says whether it stays");
    assert!(fits(room(need())), "exactly the room that it needs");
    assert!(fits(room(need() - 0.4)), "a hair of slack: the room is read from a box that is laid out on whole points");
    assert!(!fits(room(need() - 1.0)), "a pane that has less is drawn without it");
    assert!(!fits(room(0.0)), "and one that has none");
}
