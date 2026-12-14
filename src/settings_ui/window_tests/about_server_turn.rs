//! The row `Session server` of the Updates page while the server that holds the panes turns into this window's build in place, after it did, and when it would not (`Session::turn`, `server_hint`,
//! `server_says`, `About::offers_to_end`). A server that is on its way to this build has no button and says that the panes keep running; one that did says so once; one that would not says why in one line
//! and keeps the button, which is then the way left; and a server that cannot turn (a build from before it) has the line and the button that it always had. What the words are is not pinned: a word is a
//! look. What is pinned is which of the lines the row says, which of the page's words it has, and when it has the button.

use super::*;
use crate::remote::Build;
use crate::session::{Holder, Turn};
use super::about_page::{About, Apart, server_line, server_not_turned, server_turn_line};
use super::updates_page::{Says, server_says};

/// What the page says under the name of the row of the server; none where the row is not drawn.
fn hint(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> Option<String> {
    cx.update(|cx| view.read(cx).server_hint())
}

/// The window tells the page what holds its panes and how that server stands with turning into this build.
fn told(cx: &mut TestAppContext, view: &Entity<SettingsView>, holder: Holder, turn: Turn, turns: bool) {
    cx.update(|cx| {
        view.update(cx, |view, cx| {
            view.set_server(holder, cx);
            view.set_server_turn(turn, turns, cx);
        })
    });
}

#[test]
fn the_row_says_that_the_server_turns_that_it_did_or_why_it_would_not_and_leaves_the_rest_to_the_old_lines() {
    let turning = about_page::SERVER_TURNING;
    // A server that is of another build and says that it can turn is about to: the same line while it is asked, and while it turns.
    for turn in [Turn::Rest, Turn::Turning] {
        for apart in [Apart::Other, Apart::Older] {
            assert_eq!(server_turn_line(apart, &turn, true).as_deref(), Some(turning), "{apart:?} {turn:?}");
        }
        // One that cannot turn has the line that it always had, which is `server_line`'s.
        assert_eq!(server_turn_line(Apart::Other, &turn, false), None, "{turn:?}");
        assert_eq!(server_line(Apart::Other, false), Some(about_page::server_other()));
    }
    // One that did turn says it once; a server of this build that never turned says nothing.
    assert_eq!(server_turn_line(Apart::Not, &Turn::Done, true).as_deref(), Some(about_page::SERVER_TURNED));
    for turn in [Turn::Rest, Turn::Turning, Turn::Refused("a pane is being replaced".to_string())] {
        assert_eq!(server_turn_line(Apart::Not, &turn, true), None, "{turn:?}");
    }
    // One that would not says why, in its own words, and that the panes keep running, whether or not it says that it can turn.
    for turns in [true, false] {
        let line = server_turn_line(Apart::Other, &Turn::Refused("a pane is being replaced".to_string()), turns).expect("a refusal is said");
        assert_eq!(line, server_not_turned("a pane is being replaced"));
        assert!(line.contains("a pane is being replaced"), "{line}");
    }
    // The server's words end with a full stop of their own: the line does not say two.
    assert_eq!(server_not_turned("a pane is being replaced."), server_not_turned("a pane is being replaced"));
    assert_ne!(server_not_turned("a start is waiting for a place"), server_not_turned("a pane is being replaced"), "it says why");
    assert_ne!(about_page::SERVER_TURNING, about_page::SERVER_TURNED);
}

#[test]
fn the_word_of_the_row_follows_the_same_facts() {
    for turn in [Turn::Rest, Turn::Turning] {
        for apart in [Apart::Other, Apart::Older] {
            // On its way to this build: it goes on by itself.
            assert_eq!(server_says(apart, &turn, true), Says::Updating, "{apart:?} {turn:?}");
            // One that cannot turn waits for the one end and start that is left, as the row always said.
            assert_eq!(server_says(apart, &turn, false), Says::Ready, "{apart:?} {turn:?}");
        }
    }
    // One that would not has stopped where only the person can go on, whether or not it said that it can turn.
    for turns in [true, false] {
        assert_eq!(server_says(Apart::Other, &Turn::Refused("busy".to_string()), turns), Says::NeedsYou, "turns={turns}");
    }
    // One that did is at rest.
    assert_eq!(server_says(Apart::Not, &Turn::Done, true), Says::UpToDate);
}

#[gpui_kit::test]
fn a_server_that_is_on_its_way_to_this_build_has_no_button_and_one_that_would_not_turn_has_it(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Updates, &Config::default());
    let other = || Holder::Server(Build::Other("0123abcde".to_string()));
    // Asked, or turning: the row and its line, and no button to press.
    for turn in [Turn::Rest, Turn::Turning] {
        told(cx, &view, other(), turn.clone(), true);
        let boxes = drawn(cx, handle);
        assert!(boxes.has("updates-state-server"), "{turn:?}: the row is drawn");
        assert!(!boxes.has("about-server-end"), "{turn:?}: nothing is asked of a person while the server turns");
        assert_eq!(hint(cx, &view).as_deref(), Some(about_page::SERVER_TURNING), "{turn:?}");
    }
    // It turned: the build is this one, the row says so once, and there is still no button.
    told(cx, &view, Holder::Server(Build::Same), Turn::Done, true);
    let boxes = drawn(cx, handle);
    assert!(boxes.has("updates-state-server") && !boxes.has("about-server-end"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    assert_eq!(hint(cx, &view).as_deref(), Some(about_page::SERVER_TURNED));
    // A server of this build that never turned has no row, whatever it says that it can do.
    told(cx, &view, Holder::Server(Build::Same), Turn::Rest, true);
    assert!(!drawn(cx, handle).has("updates-state-server"));
    assert_eq!(hint(cx, &view), None);
    // It would not: the reason in one line, and the button is the way left.
    told(cx, &view, other(), Turn::Refused("a pane is being replaced".to_string()), true);
    let boxes = drawn(cx, handle);
    assert!(boxes.has("about-server-end"), "a server that would not turn has the button: {:?}", boxes.0.keys().collect::<Vec<_>>());
    assert_eq!(hint(cx, &view), Some(server_not_turned("a pane is being replaced")));
    // A server that cannot turn at all has the line and the button that it always had.
    told(cx, &view, other(), Turn::Rest, false);
    let boxes = drawn(cx, handle);
    assert!(boxes.has("updates-state-server") && boxes.has("about-server-end"), "{:?}", boxes.0.keys().collect::<Vec<_>>());
    assert_eq!(hint(cx, &view), Some(about_page::server_other()));
    // A page that is read again keeps what the window told it.
    told(cx, &view, other(), Turn::Turning, true);
    cx.update(|cx| view.update(cx, |view, _| view.about = view.about.read_again(&view.config)));
    assert!(!drawn(cx, handle).has("about-server-end"), "what the window told of the turn is kept when the page is read again");
    assert_eq!(hint(cx, &view).as_deref(), Some(about_page::SERVER_TURNING));
}

#[test]
fn the_button_stands_for_a_server_of_another_build_unless_it_is_on_its_way() {
    let mut about = About::read(&Config::default());
    about.server = Some(Holder::Server(Build::Other("0123abcde".to_string())));
    for (turn, turns, offers) in [
        (Turn::Rest, true, false),
        (Turn::Turning, true, false),
        (Turn::Refused("busy".to_string()), true, true),
        (Turn::Rest, false, true),
        (Turn::Turning, false, true),
        (Turn::Done, true, true),
    ] {
        about.turn = turn.clone();
        about.turns = turns;
        assert_eq!(about.offers_to_end(), offers, "{turn:?} turns={turns}");
    }
    // A server that is of this build, and a window with a server of its own, have no button whatever was told of turning.
    for holder in [Holder::Server(Build::Same), Holder::ThisWindow] {
        about.server = Some(holder.clone());
        about.turn = Turn::Refused("busy".to_string());
        about.turns = true;
        assert!(!about.offers_to_end(), "{holder:?}");
    }
    // A server that names no build is from before the turn: it cannot, and has the button.
    about.server = Some(Holder::Server(Build::Older));
    about.turn = Turn::Rest;
    about.turns = false;
    assert!(about.offers_to_end());
}

#[gpui_kit::test]
fn a_page_that_said_turning_says_that_nobody_answered_when_the_wait_runs_out_without_being_told_again(cx: &mut TestAppContext) {
    use std::{cell::Cell, rc::Rc, time::{Duration, Instant}};
    let (_guard, handle, view) = settings_window(cx, Page::Updates, &Config::default());
    // The window's session has a server of another build that it asked to turn into this one, and that has said nothing since.
    let session = crate::session::Session::from_panes_for_test(1, Vec::new());
    let asked = Instant::now();
    session.asked_to_turn_for_test(asked);
    // The page is given the way to read it, once; the test moves the clock that it is read at.
    let waited = Rc::new(Cell::new(Duration::ZERO));
    cx.update(|cx| {
        view.update(cx, |view, cx| {
            let (session, waited) = (session.clone(), waited.clone());
            view.follow_server(
                move || {
                    let (turn, wait_left) = session.turn_waiting_at(asked + waited.get());
                    (Holder::Server(session.server_build_against(crate::BUILD)), turn, true, wait_left)
                },
                cx,
            );
        })
    });
    let boxes = drawn(cx, handle);
    assert!(boxes.has("updates-state-server") && !boxes.has("about-server-end"), "the answer is on its way: the row, and nothing to press");
    assert_eq!(hint(cx, &view).as_deref(), Some(about_page::SERVER_TURNING));
    // The wait for it runs out and nobody tells the page: the next draw says what the row says of an ask that nobody answered, and the button is the way left.
    waited.set(crate::session::TURN_LASTS + Duration::from_secs(1));
    let boxes = drawn(cx, handle);
    let unanswered = session.turn_at(asked + waited.get());
    assert!(matches!(unanswered, Turn::Refused(_)), "{unanswered:?}");
    assert_eq!(hint(cx, &view), server_turn_line(Apart::Other, &unanswered, true));
    assert_ne!(hint(cx, &view).as_deref(), Some(about_page::SERVER_TURNING));
    assert!(boxes.has("about-server-end"), "a server that did not answer has the button: {:?}", boxes.0.keys().collect::<Vec<_>>());
    // A page that is read again (a press of `Check now`) goes on reading it, and says what it says then.
    cx.update(|cx| view.update(cx, |view, _| view.about = view.about.read_again(&view.config)));
    waited.set(Duration::ZERO);
    drawn(cx, handle);
    assert_eq!(hint(cx, &view).as_deref(), Some(about_page::SERVER_TURNING), "the page that was read again still follows the server");
}
