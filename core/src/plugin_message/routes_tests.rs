//! Two windows that ask one plugin for the trees of messages, played with no window and no plugin (`plugin_message::routes`): a window that is closed, in either order, never leaves the one that is
//! left without answers, what was given to a closed window is asked again through the one that is left, and an answer is taken only from the window that the ask was given to.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};

use serde_json::json;

use super::Role;
use super::book::*;
use super::choice::Provider;
use super::routes::{self, Routes};
use super::tree::Tree;

const MS: Duration = Duration::from_millis(1);

/// A window as a test plays it: its half takes the asks that it is given into an inbox, while it is there, and does nothing else.
struct Window {
    id: u64,
    half: Cell<bool>,
    inbox: RefCell<Vec<Ask>>,
}

impl Window {
    fn take(&self, ask: &Ask) -> bool {
        if !self.half.get() {
            return false;
        }
        self.inbox.borrow_mut().push(ask.clone());
        true
    }

    /// The numbers of the asks that it was given and has not answered.
    fn given(&self) -> Vec<u64> {
        self.inbox.borrow().iter().map(|ask| ask.id).collect()
    }
}

/// The book and the windows, as the Thread's thread-local holds them.
struct World {
    book: Book<u32>,
    routes: Routes<Rc<Window>>,
}

fn key(ix: usize) -> Key {
    Key { session: 7, ix }
}

/// The watcher of the row of the message `ix`: what the book gives back for a row that has to be drawn again.
fn row(ix: usize) -> u32 {
    100 + ix as u32
}

fn nothing(moved: &Moved<u32>) -> bool {
    moved.watchers.is_empty() && moved.asks.is_empty() && !moved.down
}

impl World {
    fn new() -> World {
        let mut book = Book::default();
        assert!(book.set_provider(Some(Provider { id: "p".to_string(), roles: vec![Role::Agent, Role::User] })));
        World { book, routes: Routes::default() }
    }

    /// A window comes: it is asked first from now on.
    fn join(&mut self, id: u64) -> Rc<Window> {
        let window = Rc::new(Window { id, half: Cell::new(true), inbox: RefCell::new(Vec::new()) });
        self.routes.install(id, window.clone());
        window
    }

    fn send(&mut self, asks: Vec<Ask>, now: Instant) {
        routes::send(&mut self.book, &self.routes, asks, now, |window, ask| window.take(ask));
    }

    /// The Thread draws the message `ix`: it is asked for when it was never asked for.
    fn draw(&mut self, ix: usize, now: Instant) -> Look {
        let (look, asks) = self.book.look(key(ix), Role::Agent, 1, || (json!({ "ix": ix }), 1), now, Some(row(ix)));
        self.send(asks, now);
        look
    }

    /// The half of `window` answers all that it was given, and what that frees goes out; the tree is a stand-in. How many answers it gave.
    fn answer(&mut self, window: &Window, now: Instant) -> usize {
        let mut given = 0;
        loop {
            let asks: Vec<Ask> = window.inbox.borrow_mut().drain(..).collect();
            if asks.is_empty() {
                return given;
            }
            for ask in asks {
                let moved = self.book.answered_by(window.id, ask.id, Ok(Tree::stock()), now);
                self.send(moved.asks, now);
                given += 1;
            }
        }
    }

    /// The window is closed. The rows that waited for it are given back, and what can go now goes out.
    fn leave(&mut self, window: &Window, now: Instant) -> Vec<u32> {
        let Moved { watchers, asks, .. } = routes::leave(&mut self.book, &mut self.routes, window.id, now);
        self.send(asks, now);
        watchers
    }

    fn drawn(&self, ix: usize) -> bool {
        self.book.drawn(key(ix), 1)
    }
}

#[test]
fn the_window_that_came_last_is_asked_first_and_a_window_that_comes_again_is_the_last_that_came() {
    let mut world = World::new();
    let now = Instant::now();
    let first = world.join(1);
    let second = world.join(2);
    for ix in 0..3 {
        world.draw(ix, now);
    }
    assert_eq!((first.given().len(), second.given().len()), (0, 3), "the asks go to the window that came last");
    assert_eq!(world.routes.asked_in_order(), vec![2, 1]);

    let mut routes: Routes<u8> = Routes::default();
    routes.install(1, 10);
    routes.install(2, 20);
    routes.install(1, 11);
    assert_eq!(routes.asked_in_order(), vec![1, 2], "a window that is put again is there once, and the last that came");
}

#[test]
fn closing_the_window_that_came_last_leaves_the_window_that_is_left_asked_and_answered() {
    let mut world = World::new();
    let now = Instant::now();
    let first = world.join(1);
    let second = world.join(2);
    // The Thread of the first window draws eight messages: the window that came last is asked, six asks go and two wait for room.
    for ix in 0..8 {
        world.draw(ix, now);
    }
    assert_eq!((first.given().len(), second.given().len()), (0, 6));
    assert_eq!(world.book.counts(), (8, 6, 2));

    // It is closed before it answered. Its six asks are taken back, the two that waited go to the window that is left, and the rows are told to draw again.
    let rows = world.leave(&second, now + 50 * MS);
    assert_eq!(rows, (0..6).map(row).collect::<Vec<_>>(), "the rows that waited for the closed window are drawn again, in the order they were asked");
    assert_eq!(first.given().len(), 2);
    assert!(world.book.down().is_none(), "it was the window that went and not the plugin: no fault");
    assert_eq!(world.book.counts(), (2, 2, 0));

    // The rows draw again and are asked again, through the window that is left.
    for ix in rows.iter().map(|watcher| (watcher - 100) as usize) {
        world.draw(ix, now + 51 * MS);
    }
    assert_eq!(first.given().len(), 6, "six places are out and the rest wait");
    assert_eq!(world.answer(&first, now + 60 * MS), 8, "the window that is left answers all of them, as they are freed");
    assert!((0..8).all(|ix| world.drawn(ix)), "every message is drawn by the plugin");
    assert_eq!(world.book.counts(), (8, 0, 0));
    assert!(world.book.down().is_none());
}

#[test]
fn closing_the_window_that_came_first_loses_nothing() {
    let mut world = World::new();
    let now = Instant::now();
    let first = world.join(1);
    let second = world.join(2);
    for ix in 0..4 {
        world.draw(ix, now);
    }
    assert_eq!(second.given().len(), 4);
    let rows = world.leave(&first, now + 10 * MS);
    assert!(rows.is_empty(), "nothing was given to the window that went, so nothing is taken back");
    assert_eq!(world.answer(&second, now + 20 * MS), 4);
    assert!((0..4).all(|ix| world.drawn(ix)));
}

#[test]
fn asks_that_were_given_to_the_window_that_came_first_are_asked_again_when_it_is_closed_after_another_came() {
    let mut world = World::new();
    let now = Instant::now();
    let first = world.join(1);
    for ix in 0..3 {
        world.draw(ix, now);
    }
    let second = world.join(2);
    for ix in 3..5 {
        world.draw(ix, now + MS);
    }
    assert_eq!((first.given().len(), second.given().len()), (3, 2), "what was asked before the second came stays with the first");

    let rows = world.leave(&first, now + 5 * MS);
    assert_eq!(rows, (0..3).map(row).collect::<Vec<_>>());
    for ix in 0..3 {
        world.draw(ix, now + 6 * MS);
    }
    assert_eq!(second.given().len(), 5);
    assert_eq!(world.answer(&second, now + 10 * MS), 5);
    assert!((0..5).all(|ix| world.drawn(ix)));
}

#[test]
fn closing_both_windows_in_either_order_leaves_nothing_out_and_nobody_drawing() {
    for order in [[1usize, 2], [2, 1]] {
        let mut world = World::new();
        let now = Instant::now();
        let windows = [world.join(1), world.join(2)];
        for ix in 0..8 {
            world.draw(ix, now);
        }
        // The answers that are in the air when the windows are closed.
        let in_the_air: Vec<(u64, u64)> = windows.iter().flat_map(|window| window.given().into_iter().map(|ask| (window.id, ask)).collect::<Vec<_>>()).collect();
        assert_eq!(in_the_air.len(), 6);

        for (step, which) in order.iter().enumerate() {
            world.leave(&windows[which - 1], now + 10 * MS);
            assert_eq!(world.routes.is_empty(), step == 1, "order {order:?}, after {} closed", step + 1);
        }
        assert!(world.book.provider().is_none(), "order {order:?}: with no window left nobody draws");
        assert_eq!(world.book.counts(), (0, 0, 0), "order {order:?}: nothing is out and nothing waits");

        for (window, ask) in in_the_air {
            let moved = world.book.answered_by(window, ask, Ok(Tree::stock()), now + 20 * MS);
            assert!(nothing(&moved), "order {order:?}: the answer of a window that is closed is not taken");
        }
        assert_eq!(world.book.counts(), (0, 0, 0));
    }
}

#[test]
fn an_answer_from_another_window_is_not_taken_and_the_ask_stays_out_for_the_right_one() {
    let mut world = World::new();
    let now = Instant::now();
    let first = world.join(1);
    let second = world.join(2);
    world.draw(0, now);
    let ask = second.inbox.borrow()[0].id;

    let foreign = world.book.answered_by(first.id, ask, Ok(Tree::stock()), now + 10 * MS);
    assert!(nothing(&foreign));
    let failed = world.book.answered_by(first.id, ask, Err("not mine".to_string()), now + 11 * MS);
    assert!(nothing(&failed), "a failure from the wrong window is no fault either");
    assert!(world.book.down().is_none());
    assert_eq!(world.book.counts().1, 1, "the ask is still out for the window that it was given to");
    assert!(!world.drawn(0));

    assert_eq!(world.answer(&second, now + 20 * MS), 1);
    assert!(world.drawn(0), "the window that it was given to answers it");
}

#[test]
fn an_answer_for_an_ask_that_was_given_to_no_window_is_not_taken() {
    let mut world = World::new();
    let now = Instant::now();
    let (_, asks) = world.book.look(key(0), Role::Agent, 1, || (json!({}), 1), now, Some(row(0)));
    assert_eq!(asks.len(), 1);
    for window in [0, 1, 2] {
        assert!(nothing(&world.book.answered_by(window, asks[0].id, Ok(Tree::stock()), now + MS)), "window {window}");
    }
    assert_eq!(world.book.counts().1, 1);
}

#[test]
fn a_window_whose_half_is_not_there_is_passed_over_for_the_one_before_it() {
    let mut world = World::new();
    let now = Instant::now();
    let first = world.join(1);
    let second = world.join(2);
    second.half.set(false);
    for ix in 0..3 {
        world.draw(ix, now);
    }
    assert_eq!((first.given().len(), second.given().len()), (3, 0), "the window whose half has not started is passed over");
    assert_eq!(world.answer(&first, now + 10 * MS), 3);
    assert!((0..3).all(|ix| world.drawn(ix)));

    second.half.set(true);
    world.draw(3, now + 20 * MS);
    assert_eq!(second.given().len(), 1, "once its half is there the window that came last is asked first again");
}

#[test]
fn asks_that_no_window_takes_hold_no_place_and_what_waited_behind_them_is_given_up_in_turn() {
    let mut world = World::new();
    let now = Instant::now();
    let only = world.join(1);
    only.half.set(false);
    for ix in 0..10 {
        assert!(matches!(world.draw(ix, now), Look::Waiting));
    }
    assert_eq!(world.book.counts(), (0, 0, 0), "an ask that nobody took holds no place, so the next message can be asked");

    // Six asks are out and two wait for room. The window can take no more: one answer frees a place, and what goes into it and what waits after it are given up one by one.
    only.half.set(true);
    for ix in 0..8 {
        world.draw(ix, now + MS);
    }
    assert_eq!(world.book.counts(), (8, 6, 2));
    only.half.set(false);
    let first_ask = only.given()[0];
    let moved = world.book.answered_by(only.id, first_ask, Ok(Tree::stock()), now + 10 * MS);
    world.send(moved.asks, now + 10 * MS);
    assert_eq!(world.book.counts(), (6, 5, 0), "the two that waited are given up, and nothing is left that nobody will answer for good");
}

#[test]
fn the_asks_of_windows_that_were_closed_are_never_counted_against_the_plugin() {
    let mut world = World::new();
    let now = Instant::now();
    let first = world.join(1);
    for round in 0..FAULTS + 2 {
        let at = now + Duration::from_millis(10 * round as u64);
        let newest = world.join(10 + round as u64);
        for ix in 0..2 {
            world.draw(round * 2 + ix, at);
        }
        assert_eq!(newest.given().len(), 2);
        let rows = world.leave(&newest, at + MS);
        assert_eq!(rows.len(), 2);
        assert!(world.book.down().is_none(), "round {round}");
    }
    assert!(world.book.draws(Role::Agent, now + 100 * MS), "the plugin is still the one that draws");
    for ix in 0..(FAULTS + 2) * 2 {
        world.draw(ix, now + 100 * MS);
    }
    assert!(world.answer(&first, now + 110 * MS) > 0);
    assert!(world.drawn(0));
}
