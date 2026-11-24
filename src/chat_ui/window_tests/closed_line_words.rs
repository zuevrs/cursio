//! The line of a finished turn says what the agent did (b2499, as Cursor 3.30 words each batch: `Edited 4 files, explored 4 files, ran 95 commands`), shut or open,
//! with `last command failed` after it where the last command did; the time of the whole turn is the title of the stamp under the answer
//! (`turn_time_title.rs`). It was the one closed line `Worked for 3s` before (b2039). The words are in `tests/closed_words.rs`; the Thread is the one of
//! `failed_command_press.rs`.
//!
//! A Thread that has a row for each call (`Calls::Every`, which a script and a golden picture have, and a person who chose it) says no time of its own. A
//! person's Thread groups the runs of a turn (`Calls::Grouped`, the default) and tells how long the calls of a run took after its words once the run is over (b2111): the
//! time the line had none of, since a run of it has no time of the turn to say (`list_slots`: `worked` is none).
//!
//! The dump of the Thread (`runs_describe`, b2112) says what the picture says, shut and after the press: the same words, the note and the number of the calls that failed.

use super::failed_command_press::{COUNT, FAILED, FIRST, settled, two_commands_failed};
use super::follow_and_line::Boxes;
use super::*;
use std::hash::{Hash, Hasher};

/// What `shut_then_opened` finds: the words of the run (and the number of its calls that failed), the boxes of the window shut and after the press, and what the dump of the
/// Thread says of its runs shut and after the press.
type Found = ((String, u32), Boxes, Boxes, Vec<String>, Vec<String>);

/// The words that `fold_words_of_run_in` gives the run for `worked`, with the time of the calls not told, and the boxes of the window while the run is shut and after
/// a press on the left end of its line, where the words are and not the note, has opened it.
fn shut_then_opened(cx: &mut TestAppContext, grouped: bool, worked: Option<u64>) -> Found {
    let (_guard, handle, terminal, view) = if grouped { grouped_window(cx, true, two_commands_failed()) } else { chat_window(cx, true, two_commands_failed()) };
    super::effort_card_frames::bring_to_front(cx, handle);
    let words = cx.update(|cx| {
        let log = terminal.read(cx).chat().expect("a conversation");
        rows::fold_words_of_run_in(&log.items, FIRST, COUNT, false, worked, None, |_| false)
    });
    let shut = settled(cx, handle, &view, 900.0);
    // What the dump of the Thread says of its runs, shut and after the press (b2112): the picture's words, for a test or a script that reads them.
    let dumped_shut = cx.update(|cx| view.read(cx).runs_describe(cx));
    let line = shut.get(&format!("chat-fold-{FIRST}")).copied().unwrap_or_else(|| panic!("the closed line is drawn: {:?}", shut.keys().collect::<Vec<_>>()));
    cx.update_window(handle, |_, window, cx| {
        let position = gpui_kit::point(px(line.0 + 12.0), px(line.1 + line.3 / 2.0));
        window.dispatch_event(
            gpui_kit::PlatformInput::MouseDown(gpui_kit::MouseDownEvent { button: gpui_kit::MouseButton::Left, position, modifiers: gpui_kit::Modifiers::none(), click_count: 1, first_mouse: false }),
            cx,
        );
        window.dispatch_event(gpui_kit::PlatformInput::MouseUp(gpui_kit::MouseUpEvent { button: gpui_kit::MouseButton::Left, position, modifiers: gpui_kit::Modifiers::none(), click_count: 1 }), cx);
    })
    .expect("the window is open");
    let opened = settled(cx, handle, &view, 900.0);
    let dumped_opened = cx.update(|cx| view.read(cx).runs_describe(cx));
    (words, shut, opened, dumped_shut, dumped_opened)
}

#[gpui_kit::test]
fn a_run_whose_turn_time_is_told_says_what_was_done_and_the_failure_when_it_is_closed_and_the_same_words_when_it_is_opened(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (words, shut, opened, dumped_shut, dumped_opened) = shut_then_opened(cx, false, Some(3));

    // The words: what was done, with the number that failed told to the dump. The 3 seconds of the turn are not in them.
    assert_eq!(words, ("Explored 1 file, ran 3 commands".to_string(), 2), "the closed line says what was done and not `Worked for 3s`");

    // The line as it is drawn: its note stands after the words, and after the press it stands where it stood, for the opened head says the same words.
    let note = format!("chat-last-failed-{FIRST}");
    assert!(shut.contains_key(&note) && opened.contains_key(&note), "the note is on the line shut and open: {:?} {:?}", shut.keys().collect::<Vec<_>>(), opened.keys().collect::<Vec<_>>());
    assert!(!shut.contains_key(&format!("chat-tool-{FAILED}")), "the run is shut: none of its rows is drawn");
    assert!(opened.contains_key(&format!("chat-tool-{FAILED}")), "and the press opened it: {:?}", opened.keys().filter(|name| name.starts_with("chat-")).collect::<Vec<_>>());
    assert!((opened[&note].0 - shut[&note].0).abs() < 1.5, "the opened head says what the closed line said, so the note stands where it stood: {:?} then {:?}", shut[&note], opened[&note]);
    assert!(!opened.contains_key(&format!("chat-tool-out-{FAILED}")), "a press on the line opens the run and no command in it");

    // The dump of the Thread says what the picture says (b2112, b2499): what was done, the note and the number of the calls that failed, shut and the same once the run is open.
    // Mended to the new fact (b3958): the Thread has room for a name, so the one file that the run began with is said by its name (`Explored lib.rs`), here and in the lines below; the words of the data keep the count.
    let dumped = ["run 1: Explored lib.rs, ran 3 commands \u{b7} last command failed | failed: 2"];
    assert_eq!(dumped_shut, dumped, "the dump of the closed run says what was done, as the line does");
    assert_eq!(dumped_opened, dumped, "and the same words once the run is open");
}

#[gpui_kit::test]
fn a_run_with_no_time_told_says_what_was_done_on_its_closed_line_as_on_its_opened_one(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (words, shut, opened, dumped_shut, dumped_opened) = shut_then_opened(cx, true, None);

    assert!(words.0.starts_with("Explored 1 file"), "{words:?}");

    let note = format!("chat-last-failed-{FIRST}");
    assert!(!shut.contains_key(&format!("chat-tool-{FAILED}")) && opened.contains_key(&format!("chat-tool-{FAILED}")), "the press opened the run");
    assert!((opened[&note].0 - shut[&note].0).abs() < 1.5, "the same words, so the note stands where it stood: {:?} then {:?}", shut[&note], opened[&note]);
    assert_eq!(dumped_shut, dumped_opened, "the dump says the same words of the run shut and open, as the line does");
    assert!(dumped_shut[0].starts_with(&format!("run {FIRST}: Explored lib.rs, ran 3 commands")), "{dumped_shut:?}");
}

/// What the calls of the turn took, as the window saw them: the read 2 seconds, the build 3, and the two tests 4 and 5. A call is timed only when the window saw it at work,
/// and no stand-in agent is seen at work in a test (the calls come finished): the times are put where the window keeps them.
fn the_calls_took(view: &Entity<ChatView>, cx: &mut TestAppContext) {
    cx.update(|cx| {
        view.update(cx, |view, cx| {
            for (at, id, secs) in [(1, "a", 2), (2, "b", 3), (3, "c", 4), (4, "d", 5)] {
                let mut hasher = std::collections::hash_map::DefaultHasher::new();
                id.to_string().hash(&mut hasher);
                view.took.insert(at, rows::Took { took: Some(std::time::Duration::from_secs(secs)), ..rows::Took::begun(hasher.finish(), std::time::Instant::now(), false) });
            }
            cx.notify();
        })
    });
}

#[gpui_kit::test]
fn the_line_of_a_grouped_run_says_how_long_its_calls_took_once_the_turn_is_over(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = grouped_window(cx, true, two_commands_failed());
    super::effort_card_frames::bring_to_front(cx, handle);
    let bare = settled(cx, handle, &view, 900.0);
    let before = cx.update(|cx| view.read(cx).runs_describe(cx));
    assert_eq!(before, ["run 1: Explored lib.rs, ran 3 commands \u{b7} last command failed | failed: 2"], "calls that were never seen at work have no time to say");

    the_calls_took(&view, cx);
    let timed = settled(cx, handle, &view, 900.0);
    let after = cx.update(|cx| view.read(cx).runs_describe(cx));
    assert_eq!(after, ["run 1: Explored lib.rs, ran 3 commands \u{b7} 14s \u{b7} last command failed | failed: 2"], "the four calls took 2, 3, 4 and 5 seconds, and the line says so after what was done");
    let name = format!("chat-fold-{FIRST}");
    assert!(timed[&name].2 > bare[&name].2 + 12.0, "the line is drawn with the time: it was {:?} wide and is {:?}", bare[&name], timed[&name]);
    assert_eq!(timed[&name].3, bare[&name].3, "as tall as before");
}

#[gpui_kit::test]
fn the_line_of_a_run_that_shows_every_call_says_no_time_of_its_calls(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = chat_window(cx, true, two_commands_failed());
    super::effort_card_frames::bring_to_front(cx, handle);
    the_calls_took(&view, cx);
    settled(cx, handle, &view, 900.0);
    let said = cx.update(|cx| view.read(cx).runs_describe(cx));
    assert_eq!(said, ["run 1: Explored lib.rs, ran 3 commands \u{b7} last command failed | failed: 2"], "a Thread of every call says what was done, as it did, and nothing of the time");
}
