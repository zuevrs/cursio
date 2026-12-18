//! The windows that ask a plugin for the trees of messages, through the book that the Thread draws from (`message_book`), each with a stand-in for its half: no window, no plugin and no thread. Two
//! windows are closed in both orders and the one that is left is asked and answered; the answer of another window's half, or of a closed window's, is not taken.

use super::*;
use crate::plugin_message::Role;
use crate::plugin_message::choice::Provider;
use crate::plugin_message::tree::Tree;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// What a window's half is to a test: it takes the asks that it is given into an inbox, while it is there.
struct Half {
    there: Cell<bool>,
    inbox: RefCell<Vec<u64>>,
}

impl Half {
    fn new() -> Rc<Half> {
        Rc::new(Half { there: Cell::new(true), inbox: RefCell::new(Vec::new()) })
    }

    fn route(self: &Rc<Half>) -> Route {
        let half = self.clone();
        Rc::new(move |ask| {
            if !half.there.get() {
                return false;
            }
            half.inbox.borrow_mut().push(ask.id);
            true
        })
    }

    fn given(&self) -> usize {
        self.inbox.borrow().len()
    }
}

/// A plugin that draws and the windows that ask it (the one that is put last is asked first), until the guard goes: the book is the thread's, and a test leaves it as it found it.
struct Drawing(Vec<u64>);

impl Drawing {
    fn by(halves: &[(u64, &Rc<Half>)]) -> Drawing {
        set_provider(Some(Provider { id: "layouts".into(), roles: vec![Role::Agent, Role::User] }));
        for (window, half) in halves {
            install(*window, half.route());
        }
        Drawing(halves.iter().map(|(window, _)| *window).collect())
    }
}

impl Drop for Drawing {
    fn drop(&mut self) {
        for window in &self.0 {
            leave(*window);
        }
        set_provider(None);
    }
}

fn offer_at(ix: usize) -> Offer {
    Offer { role: Role::Agent, key: Key { session: 5, ix }, rev: 1, ix }
}

/// The Thread draws the message `ix`, and so asks for its tree when it never did.
fn draw(ix: usize) {
    look(&offer_at(ix), || (serde_json::json!({ "ix": ix }), 1), &WeakEntity::<ChatView>::new_invalid());
}

fn drawn(ix: usize) -> bool {
    STATE.with(|state| state.borrow().book.drawn(offer_at(ix).key, 1))
}

fn asks_out() -> usize {
    STATE.with(|state| state.borrow().book.counts().1)
}

/// The half of window `window` answers all that it was given, and what that frees goes out; the tree is a stand-in.
fn answer_all(window: u64, half: &Half) {
    loop {
        let given: Vec<u64> = half.inbox.borrow_mut().drain(..).collect();
        if given.is_empty() {
            return;
        }
        for ticket in given {
            send(answered(window, ticket, Ok(Tree::stock())).asks);
        }
    }
}

fn nothing(moved: &Moved<Watcher>) -> bool {
    moved.watchers.is_empty() && moved.asks.is_empty() && !moved.down
}

#[test]
fn closing_two_windows_in_either_order_leaves_the_window_that_is_left_asked_and_answered() {
    for last_comes_off_first in [true, false] {
        let (first, second) = (Half::new(), Half::new());
        let _drawing = Drawing::by(&[(1, &first), (2, &second)]);
        for ix in 0..8 {
            draw(ix);
        }
        assert_eq!((first.given(), second.given()), (0, 6), "the window that came last is asked, six at most");

        let (gone, stays, half) = if last_comes_off_first { (2, 1, &first) } else { (1, 2, &second) };
        let moved = leave(gone);
        let rows: Vec<usize> = moved.watchers.iter().map(|watcher| watcher.row).collect();
        send(moved.asks);
        assert_eq!(rows.len(), if last_comes_off_first { 6 } else { 0 }, "what was asked of the window that went is taken back, and nothing else");
        for ix in rows {
            draw(ix);
        }
        answer_all(stays, half);
        assert!((0..8).all(drawn), "the window that came last went first: {last_comes_off_first}");
        assert!(held_down().is_none(), "no fault for the plugin");
    }
}

#[test]
fn an_answer_from_the_half_of_another_window_or_of_a_closed_one_is_not_taken() {
    let (first, second) = (Half::new(), Half::new());
    let _drawing = Drawing::by(&[(1, &first), (2, &second)]);
    draw(0);
    let ticket = second.inbox.borrow()[0];
    assert!(nothing(&answered(1, ticket, Ok(Tree::stock()))));
    assert!(!drawn(0));
    assert_eq!(asks_out(), 1, "the ask is still out for the window that it was given to");

    let moved = leave(2);
    send(moved.asks);
    assert!(nothing(&answered(2, ticket, Ok(Tree::stock()))), "the answer of a window that is closed is not taken");
    assert!(!drawn(0));
    draw(0);
    answer_all(1, &first);
    assert!(drawn(0), "the message is asked again of the window that is left");
    assert!(held_down().is_none());
}

#[test]
fn a_window_whose_half_is_not_there_is_passed_over_and_with_none_there_no_place_is_held() {
    let (first, second) = (Half::new(), Half::new());
    let _drawing = Drawing::by(&[(1, &first), (2, &second)]);
    second.there.set(false);
    for ix in 0..3 {
        draw(ix);
    }
    assert_eq!((first.given(), second.given()), (3, 0));
    first.there.set(false);
    for ix in 3..12 {
        draw(ix);
    }
    assert_eq!(asks_out(), 3, "an ask that no half took is given up, so the messages after it are still asked");
}
