//! `Ask before archiving a session` (the card `Ask first` of Settings, General, `ask_before_archive`): Archive on a row of the Sessions panel, through the real input path. Where the switch is on, the first press says
//! what it would do and puts nothing away, and the same press after the reading puts the session away; where it is off, one press does, as it always did. Taking a session out of the fold asks nothing either way.

use super::session_archive_tests::{mark_of, panel, past, point_at, settle};
use super::*;
use crate::workspace::popover_kit::click_at;
use gpui_kit::TestAppContext;

const ASKS: &str = "Archive this session? Archive it again to confirm";

/// The line the window says at its foot now.
fn said(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Option<String> {
    view.read_with(cx, |ws, _| ws.notice_text_for_test())
}

#[gpui_kit::test]
fn archive_asks_once_where_the_switch_is_on_and_the_same_press_after_the_reading_puts_the_session_away(cx: &mut TestAppContext) {
    let run = session_marks::now_ms();
    let list = vec![past(&format!("ask-{run}-1"), "Fix the loader", 60), past(&format!("ask-{run}-2"), "Write the changelog", 120)];
    let (_guard, handle, view) = panel(cx, 244.0, list.clone());
    cx.update(|cx| view.update(cx, |ws, _| ws.config.ask_before_archive = true));
    settle(cx, handle);
    point_at(cx, handle, "session-earlier-0");
    let (x, y) = crate::probe::centre("session-archive-0").expect("the button of the pointed row is drawn");

    click_at(cx, handle, x, y);
    assert!(mark_of(cx, &view, &list[0]).is_none(), "the first press asks, and puts nothing away");
    assert_eq!(said(cx, &view).as_deref(), Some(ASKS));

    // The question has been read, and the hand has rested on the button for the hold that a press of Archive keeps the buttons clear for: the same press is the answer.
    cx.update(|cx| view.update(cx, |ws, _| ws.asking.age_for_test(Duration::from_secs(1))));
    crate::widgets::advance_clock(session_buttons::HOLD + Duration::from_millis(50));
    click_at(cx, handle, x, y);
    assert!(mark_of(cx, &view, &list[0]).is_some_and(|mark| mark.hidden), "the same press after the reading puts the session away");
    assert!(mark_of(cx, &view, &list[1]).is_none(), "and only that one");
}

#[gpui_kit::test]
fn archive_is_one_press_as_it_always_was_where_the_switch_is_off(cx: &mut TestAppContext) {
    let run = session_marks::now_ms();
    let list = vec![past(&format!("ask-off-{run}-1"), "Fix the loader", 60), past(&format!("ask-off-{run}-2"), "Write the changelog", 120)];
    let (_guard, handle, view) = panel(cx, 244.0, list.clone());
    assert!(!view.read_with(cx, |ws, _| ws.config.ask_before_archive), "the switch is off as the window comes");
    settle(cx, handle);
    point_at(cx, handle, "session-earlier-0");
    let (x, y) = crate::probe::centre("session-archive-0").expect("the button of the pointed row is drawn");
    click_at(cx, handle, x, y);
    assert!(mark_of(cx, &view, &list[0]).is_some_and(|mark| mark.hidden), "one press puts it away");
    assert_ne!(said(cx, &view).as_deref(), Some(ASKS), "and nothing is asked");
}
