//! Who else is attached to the server that holds this window's panes, as the foot of the Sessions list says it (b3716): a quiet line under the sessions, only where another
//! window is attached, that follows what the server tells and is gone when nobody else is there. The server's side and the wire are `server_presence_tests.rs` and
//! `wire/away_tests.rs`; what is pinned here is the choice of the words and that the list shows them.

use super::session_archive_tests::{described, panel, past, settle};
use super::session_presence::{Told, words};
use super::*;
use crate::workspace::popover_kit::spots;
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};

const LINE: &str = "state-sessions-attached";

fn told(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>, others: u32, away: u32, away_for: Option<Duration>) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |ws, cx| ws.on_news(News::Attached { others, away, away_for }, window, cx))).expect("the window is open");
    settle(cx, handle);
}

#[test]
fn there_is_nothing_to_say_where_no_other_window_is_attached_and_the_words_follow_the_count() {
    let five = Some(Duration::from_secs(300));
    assert_eq!(words(0, 0, None), None, "a window that is alone says nothing");
    assert_eq!(words(0, 2, five), None, "and a count of away windows with no other window is no count");
    let one = words(1, 0, None).expect("one other window");
    let three = words(3, 0, None).expect("three other windows");
    assert_ne!(one, three, "a window and windows are not said alike");
    assert!(three.contains('3') && !three.contains("5m"), "the count of the windows is in the line, and no time where nobody is away: {three}");
    let some_away = words(3, 1, five).expect("some away");
    assert!(some_away.starts_with(&three), "what is said of the ones that are away is added to the count of windows: {some_away}");
    assert!(some_away.contains("5m"), "how long the one that went away first has been away is said on the one ladder of times: {some_away}");
    assert_ne!(words(3, 1, None), Some(some_away.clone()), "a length that is not known is left out and not guessed");
    // One window that is away is not counted twice; several are counted.
    let alone_away = words(1, 1, five).expect("one away");
    assert_eq!(alone_away.matches('1').count(), 1, "one window is said once: {alone_away}");
    let both_away = words(2, 2, five).expect("both away");
    assert_eq!(both_away.matches('2').count(), 2, "two windows that are both away say the number again, for it is the number of the ones that are away: {both_away}");
}

#[test]
fn the_length_of_time_grows_by_the_window_s_own_clock_from_the_moment_it_was_told() {
    let heard = Told::new(2, 1, Some(Duration::from_secs(60)));
    let now = Instant::now();
    let at_first = heard.line(now).expect("a line");
    let later = heard.line(now + Duration::from_secs(300)).expect("a line");
    assert!(at_first.contains("1m"), "{at_first}");
    assert!(later.contains("6m"), "a minute that the server said and five that this window has had it since: {later}");
    assert_eq!(Told::new(0, 0, None).line(now), None, "no other window, no line");
}

#[gpui_kit::test]
fn a_line_under_the_sessions_says_who_else_is_attached_and_is_gone_when_nobody_is(cx: &mut TestAppContext) {
    let (_guard, handle, view) = panel(cx, 244.0, vec![past("presence-1", "Add the parser", 10), past("presence-2", "Fix the printer", 20)]);
    settle(cx, handle);
    assert!(!spots(cx, handle, "state-sessions-").contains_key(LINE), "a window that is alone has nothing to say");
    assert!(!described(cx, &view).contains("sessions attached"), "and the report of the panel says nothing of it");

    told(cx, handle, &view, 2, 1, Some(Duration::from_secs(300)));
    let boxes = spots(cx, handle, "s");
    let (line, last) = (boxes.get(LINE).expect("the line is drawn"), boxes.get("session-earlier-1").expect("the last session"));
    assert!(line[1] >= last[1] + last[3] - 1.0, "the line stands under the last session, in the foot of the list: {line:?} {last:?}");
    let out = described(cx, &view);
    assert!(out.contains("sessions attached: others 2 | away 1 | for 5m"), "the report says what the server told: {out}");

    // A new count takes the place of the old one, and one with nobody away says no length.
    told(cx, handle, &view, 1, 0, None);
    let out = described(cx, &view);
    assert!(out.contains("sessions attached: others 1 | away 0") && !out.contains("| for"), "{out}");

    // The other windows are gone: the line is too.
    told(cx, handle, &view, 0, 0, None);
    assert!(!spots(cx, handle, "state-sessions-").contains_key(LINE), "nobody else is attached, so there is nothing under the sessions");
    assert!(!described(cx, &view).contains("sessions attached"));
}
