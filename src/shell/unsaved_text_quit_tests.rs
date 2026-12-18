//! Text that was changed in a file (`Edit here`) and not saved is held by the window and kept nowhere else, so the ways to end the window that would drop it ask first: the first press says
//! how many files and the window stays, and the same press again, after the time to read it, goes on and lets the text go. They ask in a run that is scripted too, since a script that closes a
//! window over a text that it changed has not saved it either. A window with no such text asks nothing, and when review comments are asked about as well they are asked after it, and neither
//! question is met twice.

use super::no_server_close_tests::{close, notes, opened, Opened};
use super::*;
use gpui_kit::TestAppContext;
use std::path::Path;

/// A text of a file of the project that was changed and not saved, as a window that was closed over it holds it.
fn unsaved(cx: &mut TestAppContext, o: &Opened, name: &str) {
    o.handle
        .update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.local().update(cx, |ws, cx| ws.unsaved_text_for_test(Path::new(name), window, cx))))
        .expect("the window is open");
}

/// How many files hold text that is not saved.
fn held(cx: &mut TestAppContext, o: &Opened) -> usize {
    o.shell.read_with(cx, |shell, cx| shell.local().read(cx).unsaved_texts())
}

/// The review of a project in the window of this Mac, with `waiting` comments that are not on a prompt.
fn review(cx: &mut TestAppContext, o: &Opened, waiting: usize) {
    o.shell.update(cx, |shell, cx| shell.local().update(cx, |ws, _| ws.review_for_test(PathBuf::from("/some/project"), waiting, 0)));
}

fn time_to_read(cx: &mut TestAppContext, o: &Opened) {
    o.shell.update(cx, |shell, cx| shell.local().update(cx, |ws, _| ws.age_quit_confirm_for_test(Duration::from_secs(1))));
}

#[gpui_kit::test]
fn closing_the_window_asks_before_it_lets_go_of_text_that_is_not_saved(cx: &mut TestAppContext) {
    let o = opened(cx);
    assert!(close(cx, &o), "a window with no such text closes at once");
    unsaved(cx, &o, "/some/project/a.txt");
    assert_eq!(held(cx, &o), 1);
    // The window of this helper is a scripted one, and it asks all the same.
    assert!(!close(cx, &o), "the first press asks and the window stays");
    let said = notes(cx, &o);
    assert!(said.len() == 1 && said[0].contains('1'), "the question counts the files that hold text that is not saved: {said:?}");
    assert_eq!(held(cx, &o), 1, "asking lets nothing go");
    assert!(!close(cx, &o), "a double press is no answer");
    assert_eq!(held(cx, &o), 1);
    time_to_read(cx, &o);
    assert!(close(cx, &o), "the press after the time to read it closes the window");
    assert_eq!(held(cx, &o), 0, "and the text goes, as the question said");
    assert!(notes(cx, &o).is_empty(), "the question is not left standing: {:?}", notes(cx, &o));
}

#[gpui_kit::test]
fn quitting_asks_the_same_question_before_it_ends_the_app(cx: &mut TestAppContext) {
    for door in ["Quit", "Quit and End All Panes"] {
        let o = opened(cx);
        unsaved(cx, &o, "/some/project/a.txt");
        unsaved(cx, &o, "/some/project/b.txt");
        o.shell.update(cx, |shell, _| shell.scripted = false);
        o.handle
            .update(cx, |_, window, cx| {
                o.shell.update(cx, |shell, cx| match door {
                    "Quit" => shell.quit(window, cx),
                    _ => shell.quit_and_end(EndAsked::ByCommand, window, cx),
                })
            })
            .expect("the window is open");
        let said = notes(cx, &o);
        assert!(said.len() == 1 && said[0].contains('2'), "{door}: the first press asks, counting the files, and the app stays: {said:?}");
        assert_eq!(held(cx, &o), 2, "{door}: nothing was let go");
    }
}

#[gpui_kit::test]
fn text_and_comments_are_asked_in_turn_and_neither_question_is_met_twice(cx: &mut TestAppContext) {
    let o = opened(cx);
    unsaved(cx, &o, "/some/project/a.txt");
    review(cx, &o, 2);
    o.shell.update(cx, |shell, _| shell.scripted = false);

    assert!(!close(cx, &o), "the first press asks about the text");
    let first = notes(cx, &o);
    assert!(first.len() == 1 && first[0].contains('1'), "the text is asked about first, one file: {first:?}");
    time_to_read(cx, &o);
    assert!(!close(cx, &o), "the second press answers the first question and meets the second");
    let second = notes(cx, &o);
    assert!(second.len() == 1 && second[0].contains('2') && second != first, "then the comments are asked about, two of them, in a question of their own: {second:?}");
    assert_eq!(held(cx, &o), 0, "the yes to the first let its text go, so that it is not asked again");
    time_to_read(cx, &o);
    assert!(close(cx, &o), "the third press answers the second question and closes the window");
}
