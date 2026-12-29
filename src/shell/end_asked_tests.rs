//! What a yes that was given in a row of the settings is to the window: an answer. The row `Session server` and the sheet `Leave` asked their own question and were told yes, so the window does not ask the
//! same question again (the press-twice of the command is for its own doors: the menu, the palette and the key), and the row that restarts the app opens it again only after the panes ended, by the way that
//! the window has (`Shell::reopen`). The shell is GPUI's test platform over a session that is closed: the panes are stand-ins, nothing is started, and what would open the app again is a counter.

use super::settings_window_tests::{Opened, ask, open_the_settings, open_view, opened, tell};
use super::*;
use crate::chat::Event;
use crate::settings_ui::SettingsEvent;
use gpui_kit::TestAppContext;
use std::cell::Cell;
use std::rc::Rc;

/// The pane of the Thread: a number that the window's own first pane does not have.
const PANE: u32 = 91;

/// A Thread that works, in a pane of its own: the command's own question counts it.
fn a_session_works(cx: &mut TestAppContext, o: &Opened) {
    ask(cx, o, |shell, window, cx| {
        let hello = Event::Hello { who: "Claude Code".into(), cwd: "/tmp".into(), ready: true, session: None };
        shell.local().update(cx, |ws, cx| ws.thread_for_test(PANE, &[Event::Reset, hello, Event::Started], window, cx));
    });
}

/// What would open the app again is a counter that says how many times it was asked to.
fn a_way_back_that_counts(cx: &mut TestAppContext, o: &Opened) -> Rc<Cell<usize>> {
    let times = Rc::new(Cell::new(0));
    let count = times.clone();
    o.shell.update(cx, |shell, _| {
        shell.reopen = Some(Rc::new(move || {
            count.set(count.get() + 1);
            Ok(())
        }));
    });
    times
}

/// Every note that a pane of the first window says.
fn notes(cx: &mut TestAppContext, o: &Opened) -> Vec<String> {
    o.shell.read_with(cx, |shell, cx| shell.local().read(cx).notes_for_test())
}

fn asks_before_ending(cx: &mut TestAppContext, o: &Opened, asked: EndAsked) -> bool {
    o.shell.update(cx, |shell, cx| shell.asks_before_ending(asked, cx))
}

#[gpui_kit::test]
fn the_yes_of_the_server_row_ends_the_panes_and_opens_cursio_again_and_the_window_asks_nothing_more(cx: &mut TestAppContext) {
    let o = opened(cx);
    let opened_again = a_way_back_that_counts(cx, &o);
    a_session_works(cx, &o);
    open_the_settings(cx, &o);
    tell(cx, &o, SettingsEvent::EndAndOpenAgain);
    assert_eq!(opened_again.get(), 1, "the yes ended the panes, and Cursio was asked to open again, once");
    assert!(notes(cx, &o).is_empty(), "the row had asked: no pane of the window asks the same question again: {:?}", notes(cx, &o));
}

#[gpui_kit::test]
fn the_yes_of_leave_ends_the_panes_without_a_second_question_and_does_not_open_cursio_again(cx: &mut TestAppContext) {
    let o = opened(cx);
    let opened_again = a_way_back_that_counts(cx, &o);
    a_session_works(cx, &o);
    open_the_settings(cx, &o);
    tell(cx, &o, SettingsEvent::QuitAndEnd);
    assert_eq!(opened_again.get(), 0, "Leave takes the app away: nothing opens it again");
    assert!(notes(cx, &o).is_empty(), "the sheet had asked: {:?}", notes(cx, &o));
}

#[gpui_kit::test]
fn where_the_window_has_no_way_back_the_yes_ends_the_panes_and_opens_nothing(cx: &mut TestAppContext) {
    let o = opened(cx);
    assert!(o.shell.read_with(cx, |shell, _| shell.reopen.is_none()), "a window of a test has no way to open the app again");
    a_session_works(cx, &o);
    open_the_settings(cx, &o);
    tell(cx, &o, SettingsEvent::EndAndOpenAgain);
    assert!(notes(cx, &o).is_empty(), "{:?}", notes(cx, &o));
}

/// What the open settings were told of the way back.
fn page_opens_again(cx: &mut TestAppContext, o: &Opened) -> bool {
    let view = open_view(cx, o).expect("the settings are open");
    cx.update(|cx| view.read(cx).opens_again_for_test())
}

#[gpui_kit::test]
fn the_page_does_not_promise_a_way_back_that_the_window_does_not_have(cx: &mut TestAppContext) {
    let o = opened(cx);
    open_the_settings(cx, &o);
    assert!(!page_opens_again(cx, &o));
}

#[gpui_kit::test]
fn the_page_says_that_cursio_opens_again_where_the_window_has_the_way(cx: &mut TestAppContext) {
    let o = opened(cx);
    let _ = a_way_back_that_counts(cx, &o);
    open_the_settings(cx, &o);
    assert!(page_opens_again(cx, &o));
}

#[gpui_kit::test]
fn the_command_asks_first_and_the_same_press_after_the_time_to_read_it_ends(cx: &mut TestAppContext) {
    let o = opened(cx);
    a_session_works(cx, &o);
    assert!(asks_before_ending(cx, &o, EndAsked::ByCommand), "the first press of the command asks, and ends nothing");
    assert_eq!(notes(cx, &o).len(), 1, "the question is said in a pane of the window: {:?}", notes(cx, &o));
    assert!(asks_before_ending(cx, &o, EndAsked::ByCommand), "a double press is no answer");
    o.shell.update(cx, |shell, cx| shell.local().update(cx, |ws, _| ws.age_quit_confirm_for_test(Duration::from_secs(1))));
    assert!(!asks_before_ending(cx, &o, EndAsked::ByCommand), "the press after the time to read it is the answer");
    assert!(notes(cx, &o).is_empty(), "and the question is not left standing: {:?}", notes(cx, &o));
}

#[gpui_kit::test]
fn an_answered_end_asks_nothing_whatever_the_panes_hold(cx: &mut TestAppContext) {
    let o = opened(cx);
    a_session_works(cx, &o);
    for asked in [EndAsked::Answered, EndAsked::AnsweredToOpenAgain] {
        assert!(!asks_before_ending(cx, &o, asked), "{asked:?}");
    }
    assert!(notes(cx, &o).is_empty(), "no question was said anywhere: {:?}", notes(cx, &o));
}

#[test]
fn the_question_of_the_quick_terminal_is_said_by_the_same_voice_as_the_others() {
    let source = crate::testkit::tree::read("src/shell.rs");
    let body = source.split("fn quit_waits_for_the_panel(").nth(1).and_then(|rest| rest.split("\n    }\n").next()).expect("the shell has the question of the panel");
    assert!(body.contains("put_question("), "the question of the panel is said by `put_question`, with the others:\n{body}");
    assert!(!body.contains("say_here("), "and not with a mark of success:\n{body}");
}
