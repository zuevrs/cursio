//! The counts of a Thread at work roll to their next number (b2033, R02 of the study of how an agent's work is said; `gif_count_roll`; way A: the whole label rolls, one
//! roll of a third of a second, held for at least `HOLD` from the last): the line of a run that goes on (`Explored 12 files` into `Explored 40 files`) and the time of the
//! live line (`10s` into `11s`). A turn that is over has a plain line, and a number that did not change never rolls. The data is in `tests/count_rolls.rs`; a roll is told
//! to a script by a second name on the box of the label, `-rolling`, for as long as it goes on.

use super::follow_and_line::began;
use super::thought_line::{Drawn, at_rest, ended, message, tell};
use super::*;
use crate::chat::{Event, How};
use crate::widgets;
use std::time::Duration;

/// `count` reads that begin and end, the first of them the `first`th.
fn reads(first: usize, count: usize) -> Vec<Event> {
    (first..first + count)
        .flat_map(|n| [began(&format!("c{n}"), &format!("Read src/file{n}.rs"), "read"), ended(&format!("c{n}"), &format!("Read src/file{n}.rs"))])
        .collect()
}

fn names_of(boxes: &Drawn, prefix: &str) -> Vec<String> {
    boxes.keys().filter(|name| name.starts_with(prefix)).cloned().collect()
}

/// The boxes of a frame drawn `ms` of the clock after the last, with nothing left in them from an earlier frame: a name that is gone is not there.
fn at(window: &mut Window, cx: &mut App, ms: u64) -> Drawn {
    widgets::advance_clock(Duration::from_millis(ms));
    frames_of(window, cx)
}

#[gpui_kit::test]
fn the_line_of_a_run_that_goes_on_rolls_to_its_new_count_when_the_hold_is_over_and_stands_still_after_the_roll(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let mut told = vec![message("read the loader"), Event::Started, Event::Working { doing: None, secs: 0 }];
    told.extend(reads(1, 2));
    let (_guard, handle, terminal, view) = grouped_window(cx, true, told);
    cx.update_window(handle, |_, window, cx| {
        at_rest(window, cx);
        let rest = at(window, cx, 0);
        assert_eq!(view.read(cx).runs_describe(cx), vec!["run 1: Explored 2 files".to_string()], "the run of the turn that goes on");
        assert!(rest.contains_key("chat-runwords-1"), "the words of the line of a run at work are named: {:?}", names_of(&rest, "chat-"));
        assert!(names_of(&rest, "chat-runwords").iter().all(|name| !name.ends_with("-rolling")), "a count that did not change does not roll: {:?}", names_of(&rest, "chat-runwords"));
        // A third call is told: the count is three in the data at once, and the line goes on saying two until what it says has been held for 1.2 s.
        tell(window, cx, &terminal, &view, reads(3, 1));
        assert_eq!(view.read(cx).runs_describe(cx), vec!["run 1: Explored 3 files".to_string()]);
        let held = at(window, cx, 0);
        assert!(held.contains_key("chat-runwords-1") && !held.contains_key("chat-runwords-1-rolling"), "held: {:?}", names_of(&held, "chat-runwords"));
        // The hold is over: the line rolls, and while it does its box has the second name.
        let rolling = at(window, cx, 1300);
        assert!(rolling.contains_key("chat-runwords-1") && rolling.contains_key("chat-runwords-1-rolling"), "the count rolls: {:?}", names_of(&rolling, "chat-runwords"));
        // A roll is a third of a second: after it the line is the plain words of the new count.
        let still = at(window, cx, 400);
        assert!(still.contains_key("chat-runwords-1") && !still.contains_key("chat-runwords-1-rolling"), "and then it stands still: {:?}", names_of(&still, "chat-runwords"));
        // The same count told again is no roll.
        tell(window, cx, &terminal, &view, vec![Event::Working { doing: None, secs: 4 }]);
        let same = at(window, cx, 2000);
        assert!(same.contains_key("chat-runwords-1") && !same.contains_key("chat-runwords-1-rolling"), "a count that is the same never rolls: {:?}", names_of(&same, "chat-runwords"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_line_of_a_turn_that_is_over_is_plain_words_and_never_rolls(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let mut told = vec![message("read the loader"), Event::Started, Event::Working { doing: None, secs: 0 }];
    told.extend(reads(1, 2));
    let (_guard, handle, terminal, view) = grouped_window(cx, true, told);
    cx.update_window(handle, |_, window, cx| {
        at_rest(window, cx);
        assert!(at(window, cx, 0).contains_key("chat-runwords-1"), "the run of the turn at work has the words that roll");
        // The turn ends with a count that is not the one the line said: no roll to it, the line of a past turn is not a live one.
        tell(window, cx, &terminal, &view, [reads(3, 2), vec![Event::Said { text: "That is what is in the loader.".into(), fresh: true }, Event::Done { how: How::Fine, words: "done".into(), secs: 4 }]].concat());
        for ms in [0, 400, 1300, 400] {
            let drawn = at(window, cx, ms);
            assert!(drawn.contains_key("chat-fold-1"), "the line of the run is drawn after {ms} ms: {:?}", names_of(&drawn, "chat-"));
            assert!(names_of(&drawn, "chat-runwords").is_empty(), "a line of a turn that is over is plain words, with no name of a live count after {ms} ms: {:?}", names_of(&drawn, "chat-"));
        }
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_run_that_is_loaded_with_its_turn_over_is_plain_words(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let mut told = vec![message("read the loader"), Event::Started];
    told.extend(reads(1, 3));
    told.push(Event::Said { text: "Done.".into(), fresh: true });
    told.push(Event::Done { how: How::Fine, words: "done".into(), secs: 4 });
    let (_guard, handle, _terminal, view) = grouped_window(cx, true, told);
    cx.update_window(handle, |_, window, cx| {
        at_rest(window, cx);
        let rest = at(window, cx, 0);
        assert!(!view.read(cx).runs_describe(cx).is_empty(), "the turn has its run");
        assert!(rest.contains_key("chat-fold-1"), "its line is drawn: {:?}", names_of(&rest, "chat-"));
        assert!(names_of(&rest, "chat-runwords").is_empty(), "and it is plain words: {:?}", names_of(&rest, "chat-"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_time_of_the_line_rolls_to_its_next_second_when_the_hold_is_over(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let at_send = vec![message("fix the build"), Event::Started, Event::Working { doing: None, secs: 0 }];
    let (_guard, handle, terminal, view) = chat_window(cx, true, at_send);
    cx.update_window(handle, |_, window, cx| {
        at_rest(window, cx);
        // The turn's clock reaches ten seconds, and the line says it from there.
        tell(window, cx, &terminal, &view, vec![Event::Working { doing: None, secs: 10 }]);
        let ten = frames_of(window, cx);
        assert!(ten.contains_key("chat-live-time"), "the time is said from ten seconds: {:?}", names_of(&ten, "chat-live"));
        assert!(!ten.contains_key("chat-live-time-rolling"), "its first number comes as it is");
        // The next second comes after the 1.2 s that a count is held for: it rolls in.
        widgets::advance_clock(Duration::from_millis(1300));
        tell(window, cx, &terminal, &view, vec![Event::Working { doing: None, secs: 11 }]);
        let eleven = frames_of(window, cx);
        assert!(eleven.contains_key("chat-live-time-rolling"), "the next second rolls in once the 1.2 s are over: {:?}", names_of(&eleven, "chat-live"));
        let after_roll = at(window, cx, 400);
        assert!(after_roll.contains_key("chat-live-time") && !after_roll.contains_key("chat-live-time-rolling"), "and it stands still after the roll: {:?}", names_of(&after_roll, "chat-live"));
        // A second that comes inside the hold waits for it: the line goes on saying the last number, and then rolls to the latest.
        tell(window, cx, &terminal, &view, vec![Event::Working { doing: None, secs: 12 }]);
        let held = at(window, cx, 300);
        assert!(!held.contains_key("chat-live-time-rolling"), "a second that is 300 ms after the last roll is held: {:?}", names_of(&held, "chat-live"));
        let later = at(window, cx, 1000);
        assert!(later.contains_key("chat-live-time-rolling"), "and it rolls when the hold is over: {:?}", names_of(&later, "chat-live"));
    })
    .unwrap();
}
