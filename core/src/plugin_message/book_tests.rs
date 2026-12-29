//! What the window asks a plugin of its messages and what it does with the answers (`plugin_message::book`): never a wait, never a stale tree, never more work than the limits.

use std::cell::Cell;
use std::time::{Duration, Instant};

use serde_json::{Value as Json, json};

use super::Role;
use super::book::*;
use super::choice::Provider;
use super::tree::Tree;

const MS: Duration = Duration::from_millis(1);

fn provider(roles: &[Role]) -> Provider {
    Provider { id: "p".to_string(), roles: roles.to_vec() }
}

fn book() -> Book<u32> {
    let mut book = Book::default();
    assert!(book.set_provider(Some(provider(&[Role::Agent, Role::User]))));
    book
}

fn key(ix: usize) -> Key {
    Key { session: 7, ix }
}

fn said(n: u64) -> impl FnOnce() -> (Json, usize) {
    move || (json!({ "n": n }), 2)
}

fn drawn(look: &Look) -> bool {
    matches!(look, Look::Drawn(_))
}

/// Looks at the message `ix` (of the words `rev`) for the agent, at `now`, and gives back what it is and the asks that went.
fn look(book: &mut Book<u32>, ix: usize, rev: u64, now: Instant) -> (Look, Vec<Ask>) {
    book.look(key(ix), Role::Agent, rev, said(ix as u64), now, None)
}

/// Asks for the message `ix` and says that it waits, giving the one ask that went.
fn asked(book: &mut Book<u32>, ix: usize, now: Instant) -> Ask {
    let (look, mut asks) = look(book, ix, 1, now);
    assert!(matches!(look, Look::Waiting), "{look:?}");
    assert_eq!(asks.len(), 1, "one ask went for the message {ix}");
    asks.remove(0)
}

#[test]
fn with_no_plugin_chosen_every_message_is_cursios_and_nothing_is_asked() {
    let mut book: Book<u32> = Book::default();
    let called = Cell::new(false);
    let (look, asks) = book.look(
        key(1),
        Role::Agent,
        1,
        || {
            called.set(true);
            (json!({}), 0)
        },
        Instant::now(),
        None,
    );
    assert!(matches!(look, Look::Stock));
    assert!(asks.is_empty());
    assert!(!called.get(), "the subject of a message is not made when no plugin draws");
    assert_eq!(book.counts(), (0, 0, 0));
}

#[test]
fn a_message_is_asked_for_once_however_often_it_is_drawn() {
    let mut book = book();
    let now = Instant::now();
    let (first, asks) = book.look(key(3), Role::Agent, 5, said(3), now, None);
    assert!(matches!(first, Look::Waiting));
    let [ask] = asks.as_slice() else { panic!("one ask: {asks:?}") };
    assert_eq!((ask.id, ask.plugin.as_str(), ask.key, ask.rev, ask.blocks), (1, "p", key(3), 5, 2));
    assert_eq!(ask.subject, json!({ "n": 3 }));

    let called = Cell::new(false);
    let (again, asks) = book.look(
        key(3),
        Role::Agent,
        5,
        || {
            called.set(true);
            (json!({}), 0)
        },
        now + 10 * MS,
        None,
    );
    assert!(matches!(again, Look::Waiting));
    assert!(asks.is_empty());
    assert!(!called.get(), "a message that was asked for is not made into a subject again");
    assert_eq!(book.counts(), (1, 1, 0));
}

#[test]
fn the_tree_that_comes_is_drawn_for_those_words_and_the_windows_that_waited_are_told() {
    let mut book = book();
    let now = Instant::now();
    let (_, asks) = book.look(key(1), Role::Agent, 9, said(1), now, Some(11));
    book.look(key(1), Role::Agent, 9, said(1), now + MS, Some(12));
    book.look(key(1), Role::Agent, 9, said(1), now + 2 * MS, Some(11));
    let moved = book.answered(asks[0].id, Ok(Tree::stock()), now + 20 * MS);
    assert_eq!(moved.watchers, vec![11, 12], "each window once, in the order they asked");
    assert!(!moved.down);

    let (drawn_now, asks) = book.look(key(1), Role::Agent, 9, said(1), now + 30 * MS, None);
    assert!(drawn(&drawn_now) && asks.is_empty());
    assert!(book.drawn(key(1), 9));
    assert!(!book.drawn(key(1), 10), "a tree is for the words it was made for");
    assert!(!book.drawn(key(2), 9));
}

#[test]
fn words_that_changed_are_asked_again_and_the_answer_for_the_old_words_is_dropped() {
    let mut book = book();
    let now = Instant::now();
    let (_, old) = book.look(key(1), Role::Agent, 1, said(1), now, Some(1));
    let (look, new) = book.look(key(1), Role::Agent, 2, said(1), now + MS, Some(1));
    assert!(matches!(look, Look::Waiting));
    assert_eq!(new.len(), 1);
    assert_eq!(new[0].rev, 2);
    assert_eq!(book.counts(), (1, 1, 0), "the old ask is no longer out");

    let moved = book.answered(old[0].id, Ok(Tree::stock()), now + 5 * MS);
    assert!(moved.watchers.is_empty() && moved.asks.is_empty() && !moved.down);
    assert!(matches!(book.look(key(1), Role::Agent, 2, said(1), now + 6 * MS, None).0, Look::Waiting));

    let moved = book.answered(new[0].id, Ok(Tree::stock()), now + 7 * MS);
    assert_eq!(moved.watchers, vec![1]);
    assert!(book.drawn(key(1), 2));
}

#[test]
fn a_message_whose_words_change_after_its_tree_came_is_asked_for_again() {
    let mut book = book();
    let now = Instant::now();
    let ask = asked(&mut book, 1, now);
    book.answered(ask.id, Ok(Tree::stock()), now + MS);
    assert!(book.drawn(key(1), 1));
    let (look, asks) = book.look(key(1), Role::Agent, 2, said(1), now + 2 * MS, None);
    assert!(matches!(look, Look::Waiting));
    assert_eq!(asks.len(), 1);
    assert!(!book.drawn(key(1), 1));
}

#[test]
fn only_so_many_asks_are_out_and_the_others_wait_their_turn_in_order() {
    let mut book = book();
    let now = Instant::now();
    let mut sent = Vec::new();
    for ix in 0..MOST_ASKED + 3 {
        let (look, asks) = look(&mut book, ix, 1, now);
        assert!(matches!(look, Look::Waiting));
        sent.extend(asks);
    }
    assert_eq!(sent.len(), MOST_ASKED);
    assert_eq!(book.counts(), (MOST_ASKED + 3, MOST_ASKED, 3));

    let moved = book.answered(sent[0].id, Ok(Tree::stock()), now + MS);
    assert_eq!(moved.asks.len(), 1);
    assert_eq!(moved.asks[0].key, key(MOST_ASKED), "the message that waited longest goes next");
    assert_eq!(book.counts(), (MOST_ASKED + 3, MOST_ASKED, 2));
}

#[test]
fn a_message_that_waits_for_its_turn_and_is_drawn_with_other_words_leaves_the_queue() {
    let mut book = book();
    let now = Instant::now();
    for ix in 0..MOST_ASKED + 2 {
        look(&mut book, ix, 1, now);
    }
    assert_eq!(book.counts(), (MOST_ASKED + 2, MOST_ASKED, 2));
    let (look, asks) = look(&mut book, MOST_ASKED, 2, now + MS);
    assert!(matches!(look, Look::Waiting) && asks.is_empty());
    assert_eq!(book.counts(), (MOST_ASKED + 2, MOST_ASKED, 2), "the old place in the queue is let go of, and the new one is taken");
}

#[test]
fn a_queue_that_is_full_leaves_the_message_cursios_and_makes_no_subject() {
    let mut book = book();
    let now = Instant::now();
    for ix in 0..MOST_ASKED + MOST_QUEUED {
        look(&mut book, ix, 1, now);
    }
    assert_eq!(book.counts(), (MOST_ASKED + MOST_QUEUED, MOST_ASKED, MOST_QUEUED));
    let called = Cell::new(false);
    let (look, asks) = book.look(
        key(1000),
        Role::Agent,
        1,
        || {
            called.set(true);
            (json!({}), 0)
        },
        now + MS,
        None,
    );
    assert!(matches!(look, Look::Stock) && asks.is_empty());
    assert!(!called.get());
    assert_eq!(book.counts(), (MOST_ASKED + MOST_QUEUED, MOST_ASKED, MOST_QUEUED));
}

#[test]
fn a_plugin_that_is_slow_leaves_the_message_cursios_and_its_late_answer_is_dropped() {
    let mut book = book();
    let t0 = Instant::now();
    let (_, asks) = book.look(key(1), Role::Agent, 1, said(1), t0, Some(5));
    let id = asks[0].id;

    // Before the time is up the timer says nothing, and the message waits.
    let early = book.expired(id, t0 + WAIT - MS);
    assert!(early.watchers.is_empty() && early.asks.is_empty() && !early.down);
    assert!(matches!(book.look(key(1), Role::Agent, 1, said(1), t0 + WAIT / 2, None).0, Look::Waiting));

    // When it is up the message is Cursio's, even before the timer has said so.
    assert!(matches!(book.look(key(1), Role::Agent, 1, said(1), t0 + WAIT, None).0, Look::Stock));
    let late = book.expired(id, t0 + WAIT);
    assert!(late.watchers.is_empty(), "no tree comes for a window that waited: it keeps what Cursio drew");
    assert!(!late.down, "one late answer is not a plugin that is down");
    assert!(matches!(book.look(key(1), Role::Agent, 1, said(1), t0 + WAIT + MS, None).0, Look::Stock));
    assert_eq!(book.counts(), (1, 0, 0));

    let after = book.answered(id, Ok(Tree::stock()), t0 + WAIT + 5 * MS);
    assert!(after.watchers.is_empty() && after.asks.is_empty());
    assert!(matches!(book.look(key(1), Role::Agent, 1, said(1), t0 + WAIT + 6 * MS, None).0, Look::Stock));
    assert!(!book.drawn(key(1), 1));
}

#[test]
fn an_answer_after_the_time_is_up_is_late_even_when_the_timer_has_not_said_so() {
    let mut book = book();
    let t0 = Instant::now();
    let (_, asks) = book.look(key(1), Role::Agent, 1, said(1), t0, Some(5));
    let moved = book.answered(asks[0].id, Ok(Tree::stock()), t0 + WAIT + MS);
    assert!(moved.watchers.is_empty());
    assert!(matches!(book.look(key(1), Role::Agent, 1, said(1), t0 + WAIT + 2 * MS, None).0, Look::Stock));
}

#[test]
fn a_failed_answer_leaves_those_words_cursios_and_other_words_are_asked_for_again() {
    let mut book = book();
    let now = Instant::now();
    let ask = asked(&mut book, 1, now);
    let moved = book.answered(ask.id, Err("the tree was wrong".to_string()), now + MS);
    assert!(moved.watchers.is_empty() && !moved.down);
    let (look, asks) = look(&mut book, 1, 1, now + 2 * MS);
    assert!(matches!(look, Look::Stock) && asks.is_empty(), "a message that failed is not asked again for the same words");
    let (look, asks) = book.look(key(1), Role::Agent, 2, said(1), now + 3 * MS, None);
    assert!(matches!(look, Look::Waiting) && asks.len() == 1);
}

#[test]
fn three_faults_within_a_minute_hold_the_plugin_down_and_every_message_is_cursios() {
    let mut book = book();
    let t0 = Instant::now();
    let mut downs = Vec::new();
    for ix in 0..3 {
        let at = t0 + Duration::from_secs(ix as u64 * 10);
        let ask = asked(&mut book, ix, at);
        downs.push(book.answered(ask.id, Err("boom".to_string()), at + MS).down);
    }
    assert_eq!(downs, vec![false, false, true]);
    assert_eq!(book.down(), Some("boom"));
    let now = t0 + Duration::from_secs(25);
    assert!(!book.draws(Role::Agent, now));
    let (look, asks) = look(&mut book, 50, 1, now);
    assert!(matches!(look, Look::Stock) && asks.is_empty());
    assert_eq!(book.counts(), (0, 0, 0), "what was kept and what was asked is let go of");
}

#[test]
fn faults_that_are_far_apart_do_not_add_up() {
    let mut book = book();
    let t0 = Instant::now();
    for (ix, secs) in [0u64, 30, 70, 100, 140].into_iter().enumerate() {
        let at = t0 + Duration::from_secs(secs);
        let ask = asked(&mut book, ix, at);
        assert!(!book.answered(ask.id, Err("slow".to_string()), at + MS).down, "the fault at {secs} s");
    }
    assert_eq!(book.down(), None);
}

#[test]
fn a_plugin_that_was_held_down_is_asked_again_after_a_while() {
    let mut book = book();
    let t0 = Instant::now();
    for ix in 0..3 {
        let ask = asked(&mut book, ix, t0);
        book.answered(ask.id, Err("boom".to_string()), t0 + MS);
    }
    assert!(book.down().is_some());
    let almost = t0 + MS + DOWN_FOR - Duration::from_secs(1);
    assert!(matches!(look(&mut book, 9, 1, almost).0, Look::Stock));
    assert!(!book.draws(Role::Agent, almost));
    let again = t0 + MS + DOWN_FOR;
    assert!(book.draws(Role::Agent, again));
    let (look, asks) = look(&mut book, 9, 1, again);
    assert!(matches!(look, Look::Waiting) && asks.len() == 1);
    assert_eq!(book.down(), None);
}

#[test]
fn a_change_of_who_draws_forgets_what_was_asked_and_what_the_old_plugin_answers_later() {
    let mut book = book();
    let now = Instant::now();
    let ask = asked(&mut book, 1, now);
    // The same plugin is no change: nothing is lost.
    assert!(!book.set_provider(Some(provider(&[Role::Agent, Role::User]))));
    assert_eq!(book.counts(), (1, 1, 0));
    // Another plugin, or one that asks for other kinds, is a change.
    assert!(book.set_provider(Some(Provider { id: "q".to_string(), roles: vec![Role::Agent, Role::User] })));
    assert_eq!(book.counts(), (0, 0, 0));
    let late = book.answered(ask.id, Ok(Tree::stock()), now + MS);
    assert!(late.watchers.is_empty() && late.asks.is_empty());
    assert!(!book.drawn(key(1), 1));
    let (_, asks) = look(&mut book, 1, 1, now + 2 * MS);
    assert_eq!(asks[0].plugin, "q", "the ask goes to the plugin that draws now");

    assert!(book.set_provider(None));
    assert!(matches!(look(&mut book, 1, 1, now + 3 * MS).0, Look::Stock));
    assert!(book.provider().is_none());
}

#[test]
fn turning_the_plugin_off_and_on_ends_what_held_it_down() {
    let mut book = book();
    let t0 = Instant::now();
    for ix in 0..3 {
        let ask = asked(&mut book, ix, t0);
        book.answered(ask.id, Err("boom".to_string()), t0 + MS);
    }
    assert!(book.down().is_some());
    assert!(book.set_provider(None));
    assert!(book.set_provider(Some(provider(&[Role::Agent, Role::User]))));
    assert_eq!(book.down(), None);
    assert!(book.draws(Role::Agent, t0 + 2 * MS));
}

#[test]
fn only_the_kinds_of_message_the_plugin_asked_for_are_drawn() {
    let mut book: Book<u32> = Book::default();
    book.set_provider(Some(provider(&[Role::Agent])));
    let now = Instant::now();
    let (look, asks) = book.look(key(1), Role::User, 1, said(1), now, None);
    assert!(matches!(look, Look::Stock) && asks.is_empty());
    assert!(!book.draws(Role::User, now));
    let (look, asks) = book.look(key(1), Role::Agent, 1, said(1), now, None);
    assert!(matches!(look, Look::Waiting) && asks.len() == 1);
}

#[test]
fn only_so_many_trees_are_kept_and_the_one_looked_at_longest_ago_goes_first() {
    let mut book = book();
    let now = Instant::now();
    for ix in 0..KEPT {
        let ask = asked(&mut book, ix, now);
        book.answered(ask.id, Ok(Tree::stock()), now + MS);
    }
    assert_eq!(book.counts().0, KEPT);
    // Looking at the first again makes the second the one that was looked at longest ago.
    assert!(drawn(&look(&mut book, 0, 1, now + 2 * MS).0));
    let extra = asked(&mut book, KEPT, now + 3 * MS);
    book.answered(extra.id, Ok(Tree::stock()), now + 4 * MS);
    assert_eq!(book.counts().0, KEPT);
    assert!(drawn(&look(&mut book, 0, 1, now + 5 * MS).0), "the one that was looked at is kept");
    assert!(drawn(&look(&mut book, KEPT, 1, now + 6 * MS).0));
    let (second, asks) = look(&mut book, 1, 1, now + 7 * MS);
    assert!(matches!(second, Look::Waiting) && asks.len() == 1, "the second was let go of, so it is asked for again");
}
