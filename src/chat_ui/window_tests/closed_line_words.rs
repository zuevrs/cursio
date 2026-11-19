//! The closed line of a finished turn (b2039): where the turn's time is told it says the time and little else (`Worked for 3s`,
//! and `last command failed` where the last command did), and what the agent did is the head of the turn once it is opened. The words are in
//! `activity::closed_line` and `tests/closed_words.rs`; the Thread is the one of `failed_command_press.rs`.
//!
//! The time is told for a run that is the whole work of its turn when a Thread has a row for each call (`Calls::Every`, which a script and a golden picture
//! have, and a person who chose it). A person's Thread groups the runs of a turn (`Calls::Grouped`, the default), and a run of it has no time of its own to
//! say (`list_slots`: `worked` is none), so its closed line says what was done, as a line has to say something, and the opened head says the same.

use super::failed_command_press::{COUNT, FAILED, FIRST, settled, two_commands_failed};
use super::follow_and_line::Boxes;
use super::*;

/// What `shut_then_opened` finds: the words of the run (and the number of its calls that failed) shut and open, the boxes of the window shut and after the press, and what the dump of the Thread says of its runs
/// shut and after the press.
type Found = ((String, u32), (String, u32), Boxes, Boxes, Vec<String>, Vec<String>);

/// The words that `fold_words_of_run_in` gives the run for `worked`, shut and open, and the boxes of the window while the run is shut and after a press on the
/// left end of its line, where the words are and not the note, has opened it.
fn shut_then_opened(cx: &mut TestAppContext, grouped: bool, worked: Option<u64>) -> Found {
    let (_guard, handle, terminal, view) = if grouped { grouped_window(cx, true, two_commands_failed()) } else { chat_window(cx, true, two_commands_failed()) };
    super::effort_card_frames::bring_to_front(cx, handle);
    let (closed, open) = cx.update(|cx| {
        let log = terminal.read(cx).chat().expect("a conversation");
        let words = |open| rows::fold_words_of_run_in(&log.items, FIRST, COUNT, open, worked, None, |_| false);
        (words(false), words(true))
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
    (closed, open, shut, opened, dumped_shut, dumped_opened)
}

#[gpui_kit::test]
fn a_run_whose_time_is_told_says_the_time_and_the_failure_when_it_is_closed_and_what_was_done_when_it_is_opened(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (closed, open, shut, opened, dumped_shut, dumped_opened) = shut_then_opened(cx, false, Some(3));

    // The words: the time alone when it is closed, the time and what was done when it is open; the number that failed is told to the dump in both.
    assert_eq!(closed, ("Worked for 3s".to_string(), 2), "the closed line is the time and no more");
    assert_eq!(open.0, "Worked for 3s \u{b7} explored 1 file, ran 3 commands", "the opened head keeps what was done");
    assert_eq!(open.1, 2);

    // The line as it is drawn: its note stands after the time, and after the press it stands after the time and what was done, which is wider.
    let note = format!("chat-last-failed-{FIRST}");
    assert!(shut.contains_key(&note) && opened.contains_key(&note), "the note is on the line shut and open: {:?} {:?}", shut.keys().collect::<Vec<_>>(), opened.keys().collect::<Vec<_>>());
    assert!(!shut.contains_key(&format!("chat-tool-{FAILED}")), "the run is shut: none of its rows is drawn");
    assert!(opened.contains_key(&format!("chat-tool-{FAILED}")), "and the press opened it: {:?}", opened.keys().filter(|name| name.starts_with("chat-")).collect::<Vec<_>>());
    assert!(opened[&note].0 > shut[&note].0 + 60.0, "the opened head says what was done as well: the note moved from {:?} to {:?}", shut[&note], opened[&note]);
    assert!(!opened.contains_key(&format!("chat-tool-out-{FAILED}")), "a press on the line opens the run and no command in it");

    // The dump of the Thread says what the picture says (b2112): the closed line is the time, its note and the number of the calls that failed, and the opened run has what was done as well.
    assert_eq!(dumped_shut, ["run 1: Worked for 3s \u{b7} last command failed | failed: 2"], "the dump of the closed run says the time and no more, as the line does");
    assert_eq!(dumped_opened, ["run 1: Worked for 3s \u{b7} explored 1 file, ran 3 commands \u{b7} last command failed | failed: 2"], "and what was done once the run is open");
}

#[gpui_kit::test]
fn a_run_with_no_time_told_says_what_was_done_on_its_closed_line_as_on_its_opened_one(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (closed, open, shut, opened, dumped_shut, dumped_opened) = shut_then_opened(cx, true, None);

    assert_eq!(closed, open, "a line has to say something: with no time to say it is what was done, shut or open");
    assert!(closed.0.starts_with("Explored 1 file"), "{closed:?}");

    let note = format!("chat-last-failed-{FIRST}");
    assert!(!shut.contains_key(&format!("chat-tool-{FAILED}")) && opened.contains_key(&format!("chat-tool-{FAILED}")), "the press opened the run");
    assert!((opened[&note].0 - shut[&note].0).abs() < 1.5, "the same words, so the note stands where it stood: {:?} then {:?}", shut[&note], opened[&note]);
    assert_eq!(dumped_shut, dumped_opened, "the dump says the same words of the run shut and open, as the line does");
    assert!(dumped_shut[0].starts_with(&format!("run {FIRST}: {}", closed.0)), "{dumped_shut:?}");
}
