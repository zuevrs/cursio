//! The review comments that no prompt has taken are held by the window and kept in no file, and putting them away by hand asks. So the ways to end the window that would drop them ask too:
//! the first press says how many go and the window stays, and the same press again, after the time to read it, goes on. Comments that are on a prompt already, a run that nobody is at
//! and a window with no comment ask nothing.

use super::no_server_close_tests::{close, notes, opened, Opened};
use super::*;
use gpui_kit::TestAppContext;

/// The review of a project in the window of this Mac, with `waiting` comments that are not on a prompt and `sent` that are.
fn review(cx: &mut TestAppContext, o: &Opened, waiting: usize, sent: usize) {
    o.shell.update(cx, |shell, cx| shell.local().update(cx, |ws, _| ws.review_for_test(PathBuf::from("/some/project"), waiting, sent)));
}

/// A person is at the window now (the helper's window is made as a script runs).
fn a_person(cx: &mut TestAppContext, o: &Opened) {
    o.shell.update(cx, |shell, _| shell.scripted = false);
}

fn time_to_read(cx: &mut TestAppContext, o: &Opened) {
    o.shell.update(cx, |shell, cx| shell.local().update(cx, |ws, _| ws.age_quit_confirm_for_test(Duration::from_secs(1))));
}

#[gpui_kit::test]
fn closing_the_window_asks_before_it_drops_comments_that_no_prompt_has_taken(cx: &mut TestAppContext) {
    let o = opened(cx);
    review(cx, &o, 2, 1);
    // A run that is scripted has nobody to ask.
    assert!(close(cx, &o), "a scripted window is not asked");
    a_person(cx, &o);
    assert!(!close(cx, &o), "the first press asks and the window stays");
    let said = notes(cx, &o);
    assert!(said.len() == 1 && said[0].contains("2 comments"), "the question counts the comments that are not on a prompt, and the one that is, is not among them: {said:?}");
    assert!(!close(cx, &o), "a double press is no answer");
    time_to_read(cx, &o);
    assert!(close(cx, &o), "the press after the time to read it closes the window");
    assert!(notes(cx, &o).is_empty(), "and the question is not left standing: {:?}", notes(cx, &o));
}

#[gpui_kit::test]
fn nothing_is_asked_where_nothing_is_lost(cx: &mut TestAppContext) {
    let o = opened(cx);
    a_person(cx, &o);
    assert!(close(cx, &o), "a window with no comment closes at once");
    review(cx, &o, 0, 3);
    assert!(close(cx, &o), "comments that are on a prompt already are not lost with the window");
    assert!(notes(cx, &o).is_empty(), "no question stands: {:?}", notes(cx, &o));
}

#[gpui_kit::test]
fn quitting_asks_the_same_question_before_it_ends_the_app(cx: &mut TestAppContext) {
    for door in ["Quit", "Quit and End All Panes"] {
        let o = opened(cx);
        review(cx, &o, 3, 0);
        a_person(cx, &o);
        o.handle
            .update(cx, |_, window, cx| {
                o.shell.update(cx, |shell, cx| match door {
                    "Quit" => shell.quit(window, cx),
                    _ => shell.quit_and_end(EndAsked::ByCommand, window, cx),
                })
            })
            .expect("the window is open");
        let said = notes(cx, &o);
        assert!(said.len() == 1 && said[0].contains("3 comments"), "{door}: the first press asks and the app stays: {said:?}");
    }
}
