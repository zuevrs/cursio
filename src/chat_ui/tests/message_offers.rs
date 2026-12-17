//! Which messages of a Thread are offered to the plugin that draws messages (`message_book`), as data with no window: the complete words of the person and of the agent, and nothing else. A permission, a
//! warning, a failure, the end of a turn, the work of a turn and an answer that is still being written are Cursio's alone, and with no plugin chosen nothing is offered at all, so the rows are the ones
//! that they always were.

use super::*;
use crate::chat::Event;
use crate::plugin_message::Role;
use crate::plugin_message::choice::Provider;
use crate::plugin_message::subject::MAX_MESSAGE;
use message_book::{marker, offer, offer_of, set_provider};

/// A plugin that draws, until the guard goes: the book is the thread's, and a test leaves it as it found it.
struct Drawing;

impl Drawing {
    fn kinds(roles: &[Role]) -> Drawing {
        set_provider(Some(Provider { id: "layouts".into(), roles: roles.to_vec() }));
        Drawing
    }

    fn both() -> Drawing {
        Drawing::kinds(&[Role::Agent, Role::User])
    }
}

impl Drop for Drawing {
    fn drop(&mut self) {
        set_provider(None);
    }
}

fn log_of(events: Vec<Event>) -> chat::ChatLog {
    let mut log = chat::ChatLog::default();
    log.apply(Event::Hello { who: "omp".into(), cwd: "/w".into(), ready: true, session: Some("session-one".into()) });
    for event in events {
        log.apply(event);
    }
    log
}

fn said(text: &str) -> Event {
    Event::Said { text: text.into(), fresh: true }
}

fn user(text: &str) -> Event {
    Event::User { text: text.into(), queued: false, files: Vec::new() }
}

fn done() -> Event {
    Event::Done { how: chat::How::Fine, words: "done".into(), secs: 2 }
}

/// A log of these items with a session, for the kinds of item that no event of a test makes.
#[allow(clippy::field_reassign_with_default)]
fn log_with(items: Vec<Item>) -> chat::ChatLog {
    let mut log = chat::ChatLog::default();
    log.session = Some("session-one".into());
    log.items = items.into();
    log
}

fn permission() -> Item {
    Item::Ask(Box::new(chat::Ask {
        id: 1,
        what: AskKind::Permission,
        title: "Run rm".into(),
        details: Vec::new(),
        offers: vec!["Allow".into()],
        shape: Default::default(),
        answer: None,
    }))
}

#[test]
fn with_no_plugin_chosen_nothing_is_offered_and_no_row_is_marked() {
    let log = log_of(vec![user("fix it"), said("Fixed."), done()]);
    assert_eq!(log.items.len(), 3, "{:?}", log.items);
    for ix in 0..log.items.len() {
        assert!(offer(&log, ix, true).is_none(), "item {ix}");
        assert!(marker(&log, ix, true).is_none(), "item {ix}");
    }
}

#[test]
fn a_plugin_that_draws_is_offered_the_complete_words_of_both_voices_and_nothing_else() {
    let _drawing = Drawing::both();
    let log = log_of(vec![user("fix it"), said("Fixed."), done()]);
    let first = offer(&log, 0, true).expect("what the person said is offered");
    assert_eq!((first.role, first.ix), (Role::User, 0));
    let second = offer(&log, 1, true).expect("what the agent said is offered");
    assert_eq!((second.role, second.ix), (Role::Agent, 1));
    assert!(offer(&log, 2, true).is_none(), "the end of a turn is Cursio's");
    assert!(marker(&log, 0, true).is_some() && marker(&log, 2, true).is_none());
}

#[test]
fn what_is_not_the_words_of_a_message_is_never_offered() {
    let _drawing = Drawing::both();
    let items = vec![
        Item::Thought("thinking".into()),
        Item::Plan(Vec::new()),
        permission(),
        Item::Note { text: "The link was lost.".into(), bad: true },
        Item::Note { text: "Switched.".into(), bad: false },
        Item::Footer { how: chat::How::Fine, words: "done".into(), secs: 1 },
        Item::Checkpoint { turn: 1, scope: "s".into(), root: "/w".into(), files: 2 },
    ];
    let log = log_with(items);
    for ix in 0..log.items.len() {
        assert!(offer(&log, ix, true).is_none(), "{:?} is no message", log.items[ix]);
        assert!(marker(&log, ix, true).is_none());
    }
}

#[test]
fn a_permission_that_waits_is_not_offered_and_the_words_around_it_still_are() {
    let _drawing = Drawing::both();
    let log = log_with(vec![Item::User { text: "delete the build".into(), queued: false, files: Vec::new() }, Item::Said("I will run it.".into()), permission(), Item::Said("Done.".into())]);
    assert!(offer(&log, 0, true).is_some() && offer(&log, 1, true).is_some());
    assert!(offer(&log, 2, true).is_none(), "the question that waits for the person is drawn by Cursio alone, whatever a plugin draws");
    assert!(offer(&log, 3, true).is_some());
}

#[test]
fn an_answer_that_is_being_written_is_not_offered_and_is_when_the_turn_is_over() {
    let _drawing = Drawing::both();
    let going = log_of(vec![user("fix it"), Event::Started, said("Fixing")]);
    assert!(going.working.is_some(), "{:?}", going.items);
    assert!(offer(&going, 1, true).is_none(), "the answer that is still being said is drawn as it is written");
    assert!(offer(&going, 0, true).is_some(), "what the person said is whole at once");
    let over = log_of(vec![user("fix it"), Event::Started, said("Fixing"), done()]);
    assert!(offer(&over, 1, true).is_some(), "it is offered when the turn is over");
}

#[test]
fn a_message_that_waits_for_its_turn_and_one_that_is_a_line_of_the_work_are_not_offered() {
    let _drawing = Drawing::both();
    let log = log_with(vec![Item::User { text: "and then this".into(), queued: true, files: Vec::new() }, Item::Said("A line of work.".into())]);
    assert!(offer(&log, 0, true).is_none(), "a message that waits is the line over the field");
    assert!(offer(&log, 1, false).is_none(), "an answer that stands in a folded run of work is not a row of its own");
    assert!(offer(&log, 1, true).is_some());
}

#[test]
fn a_plugin_is_offered_only_the_kinds_of_message_that_it_asked_for() {
    let log = log_of(vec![user("fix it"), said("Fixed."), done()]);
    {
        let _drawing = Drawing::kinds(&[Role::Agent]);
        assert!(offer(&log, 0, true).is_none() && offer(&log, 1, true).is_some());
    }
    {
        let _drawing = Drawing::kinds(&[Role::User]);
        assert!(offer(&log, 0, true).is_some() && offer(&log, 1, true).is_none());
    }
    assert!(offer(&log, 0, true).is_none() && offer(&log, 1, true).is_none(), "the guard gives the Thread back");
}

#[test]
fn blank_words_and_words_beyond_the_most_are_not_offered_and_a_thread_with_no_session_has_none() {
    let _drawing = Drawing::both();
    let (most, more) = ("a".repeat(MAX_MESSAGE), "a".repeat(MAX_MESSAGE + 1));
    for (words, offered) in [("   ", false), ("a", true), (most.as_str(), true), (more.as_str(), false)] {
        let log = log_with(vec![Item::Said(words.to_string())]);
        assert_eq!(offer(&log, 0, true).is_some(), offered, "{} bytes", words.len());
    }
    assert!(offer_of(Role::Agent, "", 0, "words", &[]).is_none(), "a Thread that has no session cannot name its messages");
}

#[test]
fn a_message_is_known_by_its_place_and_by_its_words_and_by_the_names_of_the_files_that_went_with_it() {
    let _drawing = Drawing::both();
    let one = offer_of(Role::User, "session-one", 4, "look at this", &["/a/shot.png".to_string()]).expect("offered");
    let again = offer_of(Role::User, "session-one", 4, "look at this", &["/b/shot.png".to_string()]).expect("offered");
    assert_eq!((one.key, one.rev), (again.key, again.rev), "the folder that a file is in is not part of what the message is");
    let other_words = offer_of(Role::User, "session-one", 4, "look at that", &["/a/shot.png".to_string()]).expect("offered");
    let other_file = offer_of(Role::User, "session-one", 4, "look at this", &["/a/other.png".to_string()]).expect("offered");
    let other_place = offer_of(Role::User, "session-one", 5, "look at this", &["/a/shot.png".to_string()]).expect("offered");
    let other_thread = offer_of(Role::User, "session-two", 4, "look at this", &["/a/shot.png".to_string()]).expect("offered");
    assert_ne!(one.rev, other_words.rev);
    assert_ne!(one.rev, other_file.rev);
    assert_ne!(one.key, other_place.key);
    assert_ne!(one.key, other_thread.key, "two Threads do not share a message's number");
    assert_eq!(one.rev, other_place.rev, "the same words are the same words wherever they stand");
}

#[test]
fn an_answer_that_a_plugin_draws_is_one_row_and_one_that_none_draws_is_a_row_for_each_block() {
    let long = format!("First.\n\n{}", "word ".repeat(2 * crate::chat_ui::code_blocks::SPLIT_BYTES));
    let rows_of = |log: &chat::ChatLog| {
        let tree = chat_tools::Tree::of(&log.items);
        let slots = slots_with_tree(&log.items, &[], &tree);
        let sigs = signatures_from_with_tree(log, &slots, 0, &tree);
        let cache = std::cell::RefCell::new(std::collections::HashMap::new());
        build_rows_range(log, &slots, &sigs, 0, 0..log.items.len(), None, &cache)
    };
    let log = log_of(vec![user("explain"), said(&long), done()]);
    let stock = rows_of(&log);
    assert_eq!(stock.iter().filter(|row| row.ix == 1).count(), 2, "an answer of two blocks that is longer than a row holds is cut into rows, as it always was");
    let drawn = {
        let _drawing = Drawing::both();
        rows_of(&log)
    };
    assert_eq!(drawn.iter().filter(|row| row.ix == 1).count(), 1, "a tree places the blocks of the answer, so the answer is one row");
    assert_eq!(drawn.len(), stock.len() - 1, "no other row came or went");
    assert_eq!(rows_of(&log).len(), stock.len(), "the rows are as they were once no plugin draws");
}

#[test]
fn a_row_is_measured_again_when_a_plugin_comes_to_draw_it_and_when_it_goes() {
    let log = log_of(vec![user("fix it"), said("Fixed."), done()]);
    let sigs_of = |log: &chat::ChatLog| {
        let tree = chat_tools::Tree::of(&log.items);
        let slots = slots_with_tree(&log.items, &[], &tree);
        signatures_from_with_tree(log, &slots, 0, &tree)
    };
    let stock = sigs_of(&log);
    let drawn = {
        let _drawing = Drawing::both();
        sigs_of(&log)
    };
    assert_ne!(stock[0], drawn[0], "what the person said is another row when a plugin draws it");
    assert_ne!(stock[1], drawn[1]);
    assert_eq!(stock[2], drawn[2], "the end of a turn is the row that it was");
    assert_eq!(sigs_of(&log), stock, "and it is the row that it was when the plugin has gone");
}
