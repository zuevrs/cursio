//! The Updates page while the wait for a server that was asked to turn runs out. The page reads the session as it is drawn, and nothing draws a page that nobody touches, so one timer draws it again when
//! the wait ends: there while a wait is on, started by the draw that sees the wait, let go when nothing waits. What is pinned is when a timer is there and when the page is drawn again; no word is.

use super::*;
use crate::remote::Build;
use crate::session::{Holder, Turn};
use super::about_page::{Watch, watch_the_wait};
use std::{cell::{Cell, RefCell}, rc::Rc, time::{Duration, Instant}};

#[test]
fn a_timer_is_started_where_a_wait_is_on_and_none_is_there_for_it_and_let_go_where_nothing_waits() {
    let left = Some(Duration::from_secs(7));
    assert_eq!(watch_the_wait(false, left), Watch::Arm(Duration::from_secs(7)), "a wait with no timer for it gets one that ends with it");
    assert_eq!(watch_the_wait(true, left), Watch::Leave, "the timer that is there is the one: no second");
    assert_eq!(watch_the_wait(true, None), Watch::Disarm, "nothing waits any more: the timer is let go");
    assert_eq!(watch_the_wait(false, None), Watch::Leave, "nothing waits and nothing runs");
}

#[test]
fn what_is_left_of_the_wait_runs_out_at_the_moment_that_the_session_says_nobody_answered() {
    let session = crate::session::Session::from_panes_for_test(1, Vec::new());
    let asked = Instant::now();
    // A server that was never asked is waited for by nobody.
    assert_eq!(session.turn_waiting_at(asked), (Turn::Rest, None));
    session.asked_to_turn_for_test(asked);
    let five = Duration::from_secs(5);
    let (turn, left) = session.turn_waiting_at(asked + five);
    assert_eq!(turn, Turn::Turning);
    let left = left.expect("a server that was asked and said nothing is waited for");
    assert!(left > crate::session::TURN_LASTS - five && left <= crate::session::TURN_LASTS - five + Duration::from_millis(5), "what is left of the wait: {left:?}");
    // The page that is drawn again when that is over finds the wait over, and no more to wait for.
    let (turn, left) = session.turn_waiting_at(asked + five + left);
    assert!(matches!(turn, Turn::Refused(_)), "{turn:?}");
    assert_eq!(left, None);
    // The turn alone is what it always was.
    assert_eq!(session.turn_at(asked + five), Turn::Turning);
}

#[test]
fn a_wait_is_left_to_a_server_of_another_build_that_began_and_to_no_other() {
    let began = Instant::now();
    let other = Build::Other("a build before this one".to_string());
    assert_eq!(crate::session::wait_left(Some(began), began, &Build::Same), None, "a server of this build is never waited for");
    assert_eq!(crate::session::wait_left(None, began, &other), None, "a wait that never began has no end");
    for build in [other, Build::Older] {
        let left = crate::session::wait_left(Some(began), began + Duration::from_secs(8), &build).expect("a wait that began");
        assert!(left > crate::session::TURN_LASTS - Duration::from_secs(8), "{left:?}");
    }
}

/// A server of another build than this window's.
fn another() -> Build {
    Build::Other("a build before this one".to_string())
}

/// How many times the page was told to draw itself again, from now on.
fn drawn_again(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> Rc<Cell<usize>> {
    let seen = Rc::new(Cell::new(0));
    let counted = seen.clone();
    cx.update(|cx| cx.observe(view, move |_, _| counted.set(counted.get() + 1)).detach());
    seen
}

fn timer_is_there(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> bool {
    cx.update(|cx| view.read(cx).about.wait_timer.is_some())
}

fn hint(cx: &mut TestAppContext, view: &Entity<SettingsView>) -> Option<String> {
    cx.update(|cx| view.read(cx).server_hint())
}

#[gpui_kit::test]
fn the_page_that_waits_for_a_server_is_drawn_again_by_one_timer_when_the_wait_ends_and_none_runs_after(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Updates, &Config::default());
    // The session says that the server is waited for, with twenty seconds to go; the test says later what it says when they are over.
    let says = Rc::new(RefCell::new((Turn::Turning, Some(Duration::from_secs(20)))));
    cx.update(|cx| {
        view.update(cx, |view, cx| {
            let says = says.clone();
            view.follow_server(
                move || {
                    let (turn, left) = says.borrow().clone();
                    (Holder::Server(another()), turn, true, left)
                },
                cx,
            );
        })
    });
    let seen = drawn_again(cx, &view);
    // Drawn again and again, the page has the one timer.
    for _ in 0..3 {
        drawn(cx, handle);
    }
    assert!(timer_is_there(cx, &view), "a wait is on: a timer ends with it");
    assert_eq!(hint(cx, &view).as_deref(), Some(about_page::SERVER_TURNING));
    // Before the wait ends the timer has not run.
    let before = seen.get();
    cx.executor().advance_clock(Duration::from_secs(19));
    cx.run_until_parked();
    assert!(timer_is_there(cx, &view), "the wait is not over, and the timer is still waiting for it");
    // The wait ends: the session says so, and the timer asks for the draw that reads it.
    *says.borrow_mut() = (Turn::Refused("it did not answer".to_string()), None);
    cx.executor().advance_clock(Duration::from_millis(1100));
    cx.run_until_parked();
    assert!(seen.get() > before, "the end of the wait asked for a draw");
    assert!(!timer_is_there(cx, &view), "the timer that ended is gone");
    drawn(cx, handle);
    assert_ne!(hint(cx, &view).as_deref(), Some(about_page::SERVER_TURNING), "the page says what it says of a server that did not answer");
    assert!(!timer_is_there(cx, &view), "nothing waits, so nothing runs");
    // Nothing runs while nothing waits: a long time on, and a draw, leave no timer.
    cx.executor().advance_clock(Duration::from_secs(600));
    cx.run_until_parked();
    drawn(cx, handle);
    assert!(!timer_is_there(cx, &view));
}

#[gpui_kit::test]
fn a_timer_that_is_there_when_the_wait_ends_without_it_is_let_go_at_the_next_draw(cx: &mut TestAppContext) {
    let (_guard, handle, view) = settings_window(cx, Page::Updates, &Config::default());
    let says = Rc::new(RefCell::new((Turn::Turning, Some(Duration::from_secs(20)))));
    cx.update(|cx| {
        view.update(cx, |view, cx| {
            let says = says.clone();
            view.follow_server(
                move || {
                    let (turn, left) = says.borrow().clone();
                    (Holder::Server(another()), turn, true, left)
                },
                cx,
            );
        })
    });
    drawn(cx, handle);
    assert!(timer_is_there(cx, &view));
    // The server turned before the wait was over: the next draw lets the timer go, and it asks for nothing when its time comes.
    *says.borrow_mut() = (Turn::Done, None);
    drawn(cx, handle);
    assert!(!timer_is_there(cx, &view));
    // The time the timer had comes and goes: what was let go has no moment to wake at, and no draw puts a timer where nothing waits.
    cx.executor().advance_clock(Duration::from_secs(60));
    cx.run_until_parked();
    drawn(cx, handle);
    assert!(!timer_is_there(cx, &view));
}
