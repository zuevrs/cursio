//! The question that the row `Session server` asks before it ends the panes, and what the row says once the person answered it (the fault: the yes was asked again by the window, in another window, and nothing
//! ended). The question names what the yes ends, as it was counted when the question opened; after the yes the row says what is happening and has no button until the window goes or the end did not take.
//! The windows are GPUI's test platform: nothing is ended, and a yes is only heard.

use super::*;
use crate::remote::Build;
use crate::session::Holder;
use about_page::{AtStake, end_question};
use std::cell::Cell;

/// What the page says under the name of the row of the server; none where the row is not drawn.
fn hint(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> Option<String> {
    cx.update(|cx| view.read(cx).server_hint())
}

/// The window tells the page that the server is older than it, so that the row is there.
fn with_an_older_server(cx: &mut TestAppContext, view: &Entity<SettingsView>) {
    cx.update(|cx| view.update(cx, |view, cx| view.set_server(Holder::Server(Build::Older), cx)));
}

fn stake(sessions: usize, working: usize, panel_program: bool) -> AtStake {
    AtStake { sessions, working, panel_program }
}

#[test]
fn the_question_names_the_sessions_and_the_ones_that_work_whichever_way_it_goes_on() {
    for opens_again in [false, true] {
        let says = |sessions, working| end_question(&stake(sessions, working, false), opens_again);
        // No session holds anything: the question is about the panes, and has no number.
        assert!(!says(0, 0).chars().any(|letter| letter.is_ascii_digit()), "{}", says(0, 0));
        // Sessions, none of them working: their number.
        assert!(says(4, 0).contains('4'), "{}", says(4, 0));
        // Some of them working: both numbers.
        let some = says(4, 1);
        assert!(some.contains('4') && some.contains('1'), "{some}");
        // All of them working: the number once.
        assert!(says(3, 3).contains('3'), "{}", says(3, 3));
        // The three are told apart, and so is one session from many.
        let all = [says(0, 0), says(4, 0), says(4, 1), says(4, 4), says(1, 0), says(1, 1)];
        for (at, one) in all.iter().enumerate() {
            for other in &all[at + 1..] {
                assert_ne!(one, other, "two situations are asked in the same words");
            }
        }
    }
}

#[test]
fn the_question_says_whether_cursio_opens_again_and_names_the_program_of_the_quick_terminal() {
    let none = stake(2, 1, false);
    assert_ne!(end_question(&none, true), end_question(&none, false), "a window that opens Cursio again says so, and one that cannot says that the person does");
    let program = stake(2, 1, true);
    let said = crate::i18n::text("A program in the quick terminal ends too.");
    for opens_again in [false, true] {
        assert!(end_question(&program, opens_again).contains(said), "the program of the quick terminal ends with the app, and the question says it");
        assert!(!end_question(&none, opens_again).contains(said), "nothing is said of a program that does not run");
    }
}

#[gpui_kit::test]
fn the_question_is_counted_as_it_opens_and_stays_what_it_said_while_it_is_open(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Updates, &Config::default());
    let counted = Rc::new(Cell::new(stake(4, 1, false)));
    let read = counted.clone();
    cx.update(|cx| view.update(cx, |view, _| view.count_what_ends(move |_| read.get())));
    with_an_older_server(cx, &view);
    drawn(cx, handle);
    click(cx, handle, "about-server-end");
    let first = hint(cx, &view);
    assert_eq!(first, Some(end_question(&stake(4, 1, false), false)), "the question names what was counted as it opened");
    // The panes change while the question is open: the yes answers the question that was read, so it does not change under the person's eyes.
    counted.set(stake(2, 2, true));
    assert_eq!(hint(cx, &view), first);
    // A question that is asked again is counted again.
    click(cx, handle, "about-server-end-no");
    click(cx, handle, "about-server-end");
    assert_eq!(hint(cx, &view), Some(end_question(&stake(2, 2, true), false)));
    assert_ne!(hint(cx, &view), first);
}

#[gpui_kit::test]
fn the_question_says_that_cursio_opens_again_only_where_the_window_told_the_page_so(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Updates, &Config::default());
    with_an_older_server(cx, &view);
    drawn(cx, handle);
    click(cx, handle, "about-server-end");
    let cannot = hint(cx, &view);
    assert_eq!(cannot, Some(end_question(&AtStake::default(), false)), "a page that is told nothing says that the person opens Cursio");
    click(cx, handle, "about-server-end-no");
    cx.update(|cx| view.update(cx, |view, cx| view.set_opens_again(true, cx)));
    drawn(cx, handle);
    click(cx, handle, "about-server-end");
    assert_eq!(hint(cx, &view), Some(end_question(&AtStake::default(), true)));
    assert_ne!(hint(cx, &view), cannot);
    // The page that is read again keeps what the window told it.
    click(cx, handle, "about-server-end-no");
    cx.update(|cx| view.update(cx, |view, _| view.about = view.about.read_again(&view.config)));
    drawn(cx, handle);
    click(cx, handle, "about-server-end");
    assert_eq!(hint(cx, &view), Some(end_question(&AtStake::default(), true)), "the way back is kept when the page is read again");
}

#[gpui_kit::test]
fn after_the_yes_the_row_says_what_is_happening_and_has_no_button_until_the_end_did_not_take(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Updates, &Config::default());
    with_an_older_server(cx, &view);
    drawn(cx, handle);
    click(cx, handle, "about-server-end");
    click(cx, handle, "about-server-end-yes");
    let going = hint(cx, &view);
    assert_eq!(going.as_deref(), Some(about_page::SERVER_ENDING));
    let buttons = |cx: &mut TestAppContext| {
        let boxes = drawn(cx, handle);
        ["about-server-end", "about-server-end-yes", "about-server-end-no"].map(|name| boxes.has(name))
    };
    assert_eq!(buttons(cx), [false, false, false], "nothing to press while the panes end");
    // A page that is read again while the panes end still says so, and still has nothing to press.
    cx.update(|cx| view.update(cx, |view, _| view.about = view.about.read_again(&view.config)));
    assert_eq!(hint(cx, &view), going);
    assert_eq!(buttons(cx), [false, false, false]);
    // The end did not take: the row says why, in the words of the window, and can be pressed again.
    let why = "the server that holds your panes did not end in time, so the panes still run".to_string();
    cx.update(|cx| view.update(cx, |view, cx| view.end_failed(Some(why.clone()), cx)));
    assert_eq!(hint(cx, &view), Some(why));
    assert_eq!(buttons(cx), [true, false, false]);
}

#[gpui_kit::test]
fn nothing_the_row_says_carries_a_tick_or_asks_to_do_it_again(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Updates, &Config::default());
    with_an_older_server(cx, &view);
    drawn(cx, handle);
    let mut said = vec![hint(cx, &view)];
    click(cx, handle, "about-server-end");
    said.push(hint(cx, &view));
    click(cx, handle, "about-server-end-yes");
    said.push(hint(cx, &view));
    cx.update(|cx| view.update(cx, |view, cx| view.end_failed(Some("the server did not end".to_string()), cx)));
    said.push(hint(cx, &view));
    for line in said.into_iter().flatten() {
        assert!(!line.contains('\u{2713}') && !line.contains('\u{2714}'), "a success mark on {line:?}");
        assert!(!line.to_lowercase().contains("again to confirm"), "the row asks once and does not ask to do it again: {line:?}");
    }
}
