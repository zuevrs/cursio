//! The copies of the items that the rows in sight are made from (`row_items`): one copy is made for as long as the rows of the log are as they were, and the first change of the rows
//! makes the next ask read the item again. The tests count what was copied and compare what the copies say, never time.

use crate::chat::{ChatLog, Event, Item, ToolState};
use crate::chat_ui::row_items::RowItems;
use std::rc::Rc;

/// A Thread that has one call that has not ended, the way the engine tells it, and a message of the agent after it.
fn with_a_call() -> ChatLog {
    let mut log = ChatLog::default();
    log.apply(Event::Hello { who: "Codex".into(), cwd: "/w".into(), ready: true, session: None });
    log.apply(Event::User { text: "go".into(), queued: false, files: Vec::new() });
    log.apply(Event::Started);
    log.apply(Event::ToolBegan { id: "1".into(), title: "cargo test".into(), kind: "execute".into(), parent: None, agent: None, args: None });
    log.apply(Event::Said { text: "Running the tests.".into(), fresh: true });
    log
}

fn call_at(log: &ChatLog) -> usize {
    log.items.iter().position(|item| matches!(item, Item::Tool(_))).expect("the call is a row of the Thread")
}

#[test]
fn a_row_that_is_asked_again_with_nothing_changed_is_the_same_copy() {
    let log = with_a_call();
    let at = call_at(&log);
    let mut kept = RowItems::default();
    let first = kept.item_of(&log, at).expect("the item is there");
    let second = kept.item_of(&log, at).expect("the item is there");
    assert!(Rc::ptr_eq(&first, &second), "the second frame made its row from the copy of the first");
    assert_eq!(kept.len(), 1, "one copy for the one row that was asked for");
}

#[test]
fn a_row_that_the_agent_changed_is_read_again() {
    let mut log = with_a_call();
    let at = call_at(&log);
    let mut kept = RowItems::default();
    let before = kept.item_of(&log, at).expect("the item is there");
    assert!(matches!(&*before, Item::Tool(tool) if tool.state == ToolState::Running));
    log.apply(Event::ToolEnded { id: "1".into(), title: "cargo test".into(), ok: true, details: Vec::new(), stopped: false });
    let after = kept.item_of(&log, at).expect("the item is there");
    assert!(!Rc::ptr_eq(&before, &after), "the copy of a row that changed is not the one that was kept");
    assert!(matches!(&*after, Item::Tool(tool) if tool.state == ToolState::Done), "the row says that the call ended");
    assert_eq!(kept.len(), 1, "the copies of the rows as they were are let go of");
}

#[test]
fn a_row_that_is_changed_in_place_by_the_window_is_read_again() {
    let mut log = with_a_call();
    let said = log.items.iter().position(|item| matches!(item, Item::Said(_))).expect("the message is a row");
    let mut kept = RowItems::default();
    let before = kept.item_of(&log, said).expect("the item is there");
    log.items[said] = Item::Said("Done.".into());
    let after = kept.item_of(&log, said).expect("the item is there");
    assert!(matches!(&*before, Item::Said(text) if text == "Running the tests."));
    assert!(matches!(&*after, Item::Said(text) if text == "Done."), "an item that the log changed under the view is not shown as it was");
}

#[test]
fn a_row_that_is_not_there_is_none_and_the_copies_stay_few() {
    let mut log = with_a_call();
    for n in 0..400 {
        log.items.push(Item::Note { text: format!("note {n}"), bad: false });
    }
    let mut kept = RowItems::default();
    assert!(kept.item_of(&log, log.items.len()).is_none(), "no row after the last");
    for ix in 0..log.items.len() {
        kept.item_of(&log, ix);
        assert!(kept.len() <= 96, "{} copies held after row {ix}", kept.len());
    }
}
