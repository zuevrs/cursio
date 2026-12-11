//! What the window's looks ask of a Thread's rows at every second (`Rows::facts`: does a tool run, how many messages wait, has a turn ended) is told from one walk over the rows that is kept
//! for as long as nothing changes them. A long Thread is thousands of rows, and the window looks at every Thread every second. These tests change the rows in the ways the window does and ask
//! again: an answer that was kept must never outlive the rows it was found in. What is counted is the walks (`FACTS_WALKS`), never time.

use super::filed_rows::FACTS_WALKS;
use super::{Item, Rows};

fn user(text: &str, queued: bool) -> Item {
    Item::User { text: text.into(), queued, files: Vec::new() }
}

/// A long Thread of messages and answers, with nothing that waits and no turn ended.
fn long() -> Vec<Item> {
    (0..2_000).map(|at| if at % 2 == 0 { user("Question", false) } else { Item::Said(format!("Answer {at}")) }).collect()
}

fn walks() -> usize {
    FACTS_WALKS.with(std::cell::Cell::get)
}

#[test]
fn a_look_at_a_thread_of_two_thousand_rows_walks_them_once_however_often_it_is_made() {
    let rows = Rows::new(long());
    let before = walks();
    for _ in 0..100 {
        let facts = rows.facts();
        assert_eq!((facts.queued_users, facts.has_user, facts.has_talked, facts.footer, facts.running_tool), (0, true, true, false, false));
    }
    assert_eq!(walks() - before, 1, "a hundred looks at rows that did not change walked them {} times", walks() - before);
}

#[test]
fn what_was_kept_of_the_rows_is_let_go_of_at_every_kind_of_change() {
    let mut rows = Rows::new(long());
    assert_eq!(rows.facts().queued_users, 0);
    let before = walks();
    rows.push(user("Next", true));
    assert_eq!(rows.facts().queued_users, 1, "a message that came and waits is seen at once");
    rows.insert(0, user("Before", true));
    assert_eq!(rows.facts().queued_users, 2, "one put in at the front is too");
    let last = rows.len() - 1;
    rows[last] = user("Next", false);
    assert_eq!(rows.facts().queued_users, 1, "one that had its turn is no more a message that waits");
    rows.pop();
    rows.remove(0);
    let facts = rows.facts();
    assert_eq!((facts.queued_users, facts.has_user), (0, true), "the rows that held them are gone");
    rows.clear();
    assert!(!rows.facts().has_user, "no rows say no message of the person");
    assert_eq!(walks() - before, 5, "each of the five looks that followed a change walked the rows once, and no more");
}

#[test]
fn a_look_that_is_made_again_after_the_rows_were_looked_at_otherwise_still_walks_nothing() {
    let rows = Rows::new(long());
    let _ = rows.facts();
    let before = walks();
    assert_eq!(rows.len(), 2_000);
    assert!(rows.asked().is_none());
    assert_eq!(rows.queued_users(), 0);
    assert!(rows.facts().has_talked);
    assert_eq!(walks() - before, 0, "the other questions that are asked of the rows are not walks for the facts, and the facts were kept");
}
